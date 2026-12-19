pub mod drums_ui;
pub mod midi_roll;
pub mod orchid;
pub mod synth_ui;
pub mod views;

use crate::audio_io::platform::AudioRouter;
use crate::drums::{DrumKitMode, DrumPreset, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES};
use crate::types::{
    home_dir, projects_dir, AudioClip, ChordQuality, ExportFormat, ExportOptions, LfoTarget,
    MasterAutoParam, SynthEngine, SynthParams, SynthWave, TrackAutoParam, TrackFxSettings,
    TransportCmd, UiTelemetry, MAX_TRACKS, STRUM_STRINGS, SYNTH_ENGINE_COUNT,
};
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Pos2, Rect, Sense, Stroke, Vec2};
use rtrb::{Consumer, Producer};
use std::f32::consts::PI;
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct TracksDropGeo {
    pub timeline_x: f32,
    pub usable_w: f32,
    pub tracks_top: f32,
    pub lane_h: f32,
    pub track_count: usize,
    pub view_start_samples: f32,
}

#[derive(PartialEq, Clone, Copy)]
pub enum ScreenTab {
    Tape,
    Tracks,
    Rack,
    Amp,
    Synth,
    Drums,
    Tuner,
}

#[derive(PartialEq, Clone, Copy)]
pub enum LauncherTab {
    New,
    Load,
    Settings,
}

#[derive(PartialEq, Clone, Copy)]
pub enum SettingsTab {
    Audio,
    Midi,
    Design,
    Remote,
    Keys,
    About,
}

#[derive(Clone, Copy)]
pub struct UiTheme {
    pub dark: bool,
    pub chassis: Color32,
    pub chassis_border: Color32,
    pub panel: Color32,
    pub panel_border: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub grid_line: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub modal_bg: Color32,
    pub modal_hdr: Color32,
    pub key_white: Color32,
    pub key_black: Color32,
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum UiThemeMode {
    Dark,
    Light,
    Field,
    Wii,
}

impl UiThemeMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Light,
            2 => Self::Field,
            3 | 4 => Self::Wii,
            _ => Self::Dark,
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Dark => 0,
            Self::Light => 1,
            Self::Field => 2,
            Self::Wii => 3,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark | Self::Field)
    }
}

#[derive(PartialEq, Clone, Copy)]
pub enum AutoTarget {
    Track(usize),
    Master,
}

#[derive(PartialEq, Clone, Copy)]
pub enum TunerPreset {
    Chromatic,
    GuitarStandard,
    GuitarEb,
    GuitarD,
    GuitarDropD,
    GuitarDropC,
    GuitarOpenG,
    GuitarDadgad,
    BassStandard,
    BassEb,
    BassDropD,
    BassD,
}

impl TunerPreset {
    pub const ALL: [TunerPreset; 12] = [
        TunerPreset::Chromatic,
        TunerPreset::GuitarStandard,
        TunerPreset::GuitarEb,
        TunerPreset::GuitarD,
        TunerPreset::GuitarDropD,
        TunerPreset::GuitarDropC,
        TunerPreset::GuitarOpenG,
        TunerPreset::GuitarDadgad,
        TunerPreset::BassStandard,
        TunerPreset::BassEb,
        TunerPreset::BassDropD,
        TunerPreset::BassD,
    ];

    pub fn category(&self) -> &'static str {
        match self {
            TunerPreset::Chromatic => "FREE",
            TunerPreset::GuitarStandard
            | TunerPreset::GuitarEb
            | TunerPreset::GuitarD
            | TunerPreset::GuitarDropD
            | TunerPreset::GuitarDropC
            | TunerPreset::GuitarOpenG
            | TunerPreset::GuitarDadgad => "GUITAR",
            TunerPreset::BassStandard
            | TunerPreset::BassEb
            | TunerPreset::BassDropD
            | TunerPreset::BassD => "BASS",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            TunerPreset::Chromatic => "CHROMATIC",
            TunerPreset::GuitarStandard => "GTR: E STANDARD",
            TunerPreset::GuitarEb => "GTR: Eb STANDARD",
            TunerPreset::GuitarD => "GTR: D STANDARD",
            TunerPreset::GuitarDropD => "GTR: DROP D",
            TunerPreset::GuitarDropC => "GTR: DROP C",
            TunerPreset::GuitarOpenG => "GTR: OPEN G",
            TunerPreset::GuitarDadgad => "GTR: DADGAD",
            TunerPreset::BassStandard => "BASS: E STANDARD",
            TunerPreset::BassEb => "BASS: Eb STANDARD",
            TunerPreset::BassDropD => "BASS: DROP D",
            TunerPreset::BassD => "BASS: D STANDARD",
        }
    }

    pub fn strings(&self) -> &'static [(u8, i32)] {
        match self {
            TunerPreset::Chromatic => &[],
            TunerPreset::GuitarStandard => &[(6, 40), (5, 45), (4, 50), (3, 55), (2, 59), (1, 64)],
            TunerPreset::GuitarEb => &[(6, 39), (5, 44), (4, 49), (3, 54), (2, 58), (1, 63)],
            TunerPreset::GuitarD => &[(6, 38), (5, 43), (4, 48), (3, 53), (2, 57), (1, 62)],
            TunerPreset::GuitarDropD => &[(6, 38), (5, 45), (4, 50), (3, 55), (2, 59), (1, 64)],
            TunerPreset::GuitarDropC => &[(6, 36), (5, 43), (4, 48), (3, 53), (2, 57), (1, 62)],
            TunerPreset::GuitarOpenG => &[(6, 38), (5, 43), (4, 50), (3, 55), (2, 59), (1, 62)],
            TunerPreset::GuitarDadgad => &[(6, 38), (5, 45), (4, 50), (3, 55), (2, 57), (1, 62)],
            TunerPreset::BassStandard => &[(4, 28), (3, 33), (2, 38), (1, 43)],
            TunerPreset::BassEb => &[(4, 27), (3, 32), (2, 37), (1, 42)],
            TunerPreset::BassDropD => &[(4, 26), (3, 33), (2, 38), (1, 43)],
            TunerPreset::BassD => &[(4, 26), (3, 31), (2, 36), (1, 41)],
        }
    }
}

pub const TE_CHASSIS: Color32 = Color32::from_rgb(214, 217, 222);
pub const TE_PANEL_DARK: Color32 = Color32::from_rgb(24, 25, 29);
pub const TE_OLED_BG: Color32 = Color32::from_rgb(6, 7, 9);
pub const TE_ORANGE: Color32 = Color32::from_rgb(255, 92, 36);
pub const TE_CYAN: Color32 = Color32::from_rgb(76, 224, 255);
pub const TE_MINT: Color32 = Color32::from_rgb(74, 232, 138);
pub const TE_AMBER: Color32 = Color32::from_rgb(255, 184, 77);
pub const TE_CORAL: Color32 = Color32::from_rgb(255, 107, 139);
pub const TE_VIOLET: Color32 = Color32::from_rgb(192, 132, 252);

pub const TRACK_COLORS: [Color32; MAX_TRACKS] = [
    Color32::from_rgb(76, 224, 255),
    Color32::from_rgb(255, 184, 77),
    Color32::from_rgb(74, 232, 138),
    Color32::from_rgb(255, 107, 139),
    Color32::from_rgb(192, 132, 252),
    Color32::from_rgb(255, 92, 36),
    Color32::from_rgb(250, 230, 85),
    Color32::from_rgb(94, 234, 212),
    Color32::from_rgb(244, 114, 182),
    Color32::from_rgb(163, 230, 53),
    Color32::from_rgb(96, 165, 250),
    Color32::from_rgb(251, 146, 60),
];

pub struct FihhlabApp {
    pub cmd_tx: Producer<TransportCmd>,
    pub ui_rx: Consumer<UiTelemetry>,
    pub midi_manager: crate::midi_io::MidiInputManager,
    pub midi_last_seen_seq: u64,
    pub midi_led_until: Option<Instant>,
    pub bg_cmd_tx: std::sync::mpsc::Sender<TransportCmd>,
    pub bg_cmd_rx: std::sync::mpsc::Receiver<TransportCmd>,
    pub bg_banner_tx: std::sync::mpsc::Sender<String>,
    pub bg_banner_rx: std::sync::mpsc::Receiver<String>,
    pub telemetry: UiTelemetry,
    pub sample_rate: f32,
    pub reel_angle: f32,
    pub tape_scrub_dragging: bool,
    pub tape_drag_reel: Option<usize>,
    pub tape_last_angle: f32,
    pub tape_drag_vel: f32,
    pub tape_flick_peak: f32,
    pub current_tab: ScreenTab,
    pub audio_router: AudioRouter,
    pub available_inputs: Vec<String>,
    pub available_outputs: Vec<String>,
    pub selected_input: String,
    pub selected_out_l: String,
    pub selected_out_r: String,
    pub buffer_size: usize,
    pub show_audio_settings: bool,
    pub remote_server: crate::remote::RemoteServer,
    pub settings_tab: SettingsTab,
    pub theme_mode: UiThemeMode,
    pub metro_volume: f32,
    pub metro_sound: u8,
    pub count_in_bars: u8,
    pub input_gain_ui: f32,
    pub ui_scale: f32,
    pub fish_icon_tex: Option<egui::TextureHandle>,
    pub show_launcher: bool,
    pub session_started: bool,
    pub launcher_tab: LauncherTab,
    pub launcher_track_choice: usize,
    pub show_export_modal: bool,
    pub is_exporting: bool,
    pub export_progress: std::sync::Arc<std::sync::atomic::AtomicU32>,
    pub export_stage: std::sync::Arc<std::sync::atomic::AtomicU32>,
    pub export_filename: String,
    pub export_format: ExportFormat,
    pub export_options: ExportOptions,
    pub show_import_modal: bool,
    pub import_path: String,
    pub available_import_files: Vec<(String, String)>,
    pub show_save_modal: bool,
    pub show_load_modal: bool,
    pub project_filename: String,
    pub overwrite_confirmed: bool,
    pub available_fihh_files: Vec<String>,
    pub show_close_confirm: bool,
    pub allow_quit: bool,
    pub snap_enabled: bool,
    pub automation_mode: bool,
    pub track_auto_param: [TrackAutoParam; MAX_TRACKS],
    pub master_auto_param: MasterAutoParam,
    pub dragging_auto_point: Option<(AutoTarget, usize)>,
    pub ruler_drag_start_bar: Option<usize>,
    pub context_menu_target: Option<(usize, usize)>,
    pub selected_audio_clip_id: Option<usize>,
    pub selected_drum_clip_index: Option<usize>,
    pub selected_midi_clip_id: Option<usize>,
    pub multi_selected_audio_clips: Vec<usize>,
    pub multi_selected_drum_clips: Vec<usize>,
    pub multi_selected_midi_clips: Vec<usize>,
    pub timeline_marquee_start: Option<Pos2>,
    pub group_loop_anchor: Option<(usize, Vec<(usize, usize)>, Vec<(usize, usize)>, Vec<(usize, usize)>)>,
    pub group_move_anchor: Option<(usize, Vec<(usize, usize, usize)>, Vec<(usize, usize, usize)>, Vec<(usize, usize, usize)>)>,
    pub copied_audio_clip: Option<AudioClip>,
    pub dragging_clip_offset: Option<(usize, usize)>,
    pub looping_clip_id: Option<usize>,
    pub trimming_clip_edge: Option<(usize, bool)>,
    pub fading_clip_edge: Option<(usize, bool)>,
    pub dragging_drum_clip: Option<(usize, usize)>,
    pub resizing_drum_clip: Option<usize>,
    pub dragging_midi_clip: Option<(usize, usize)>,
    pub resizing_midi_clip: Option<usize>,
    pub looping_midi_clip: Option<usize>,
    pub rack_selected_track: usize,
    pub rack_fx_open: Option<usize>,
    pub rack_vst_mode: bool,
    pub vst_catalog: Vec<crate::vst_host::VstPluginInfo>,
    pub vst_scanned: bool,
    pub vst_search_query: String,
    pub vst_format_filter: Option<crate::vst_host::VstFormat>,
    pub vst_param_query: String,
    pub vst_picker_slot: Option<usize>,
    pub vst_edit_slot: Option<usize>,
    pub track_vst_ui: [[Option<crate::vst_host::VstSlotUiInfo>; crate::vst_host::MAX_VST_SLOTS]; MAX_TRACKS],
    pub pending_role_change: Option<(usize, crate::presets::TrackRole)>,
    pub selected_vocal_preset: [usize; MAX_TRACKS],
    pub selected_amp_preset: [usize; MAX_TRACKS],
    pub track_fx_ui: [TrackFxSettings; MAX_TRACKS],
    pub master_drive_ui: f32,
    pub master_grain_ui: f32,
    pub master_gain_ui: f32,
    pub master_speed_ui: f32,
    pub synth_engine: SynthEngine,
    pub show_synth_instruments_modal: bool,
    pub synth_carousel_idx: usize,
    pub synth_carousel_drag_px: f32,
    pub show_amp_presets_modal: bool,
    pub amp_carousel_idx: usize,
    pub amp_carousel_drag_px: f32,
    pub amp_carousel_cat: Option<&'static str>,
    pub custom_amp_presets: Vec<crate::presets::CustomAmpPreset>,
    pub show_save_custom_amp: bool,
    pub custom_amp_name: String,
    pub show_add_pedal_modal: bool,
    pub fx_sync_hold_frames: u8,
    pub dragging_pedal_slot: Option<usize>,
    pub synth_search_query: String,
    pub amp_search_query: String,
    pub drum_search_query: String,
    pub vocal_search_query: String,
    pub pending_synth_switch: Option<SynthEngine>,
    pub synth_sync_gen_seen: u64,
    pub synth_ui_track: usize,
    pub track_synth_engine: [SynthEngine; MAX_TRACKS],
    pub track_synth_preset: [u8; MAX_TRACKS],
    pub track_synth_params: [SynthParams; MAX_TRACKS],
    pub synth_preset_bank: [u8; SYNTH_ENGINE_COUNT],
    pub synth_params_bank: [SynthParams; SYNTH_ENGINE_COUNT],
    pub synth_baseline_bank: [SynthParams; SYNTH_ENGINE_COUNT],
    pub synth_octave: i32,
    pub synth_sustain: bool,
    pub synth_sustain_latched: bool,
    pub synth_osc2_interval: i8,
    pub synth_filter_24db: bool,
    pub synth_noise: f32,
    pub poly_notes_down: [bool; 128],
    pub orchid: orchid::OrchidState,
    pub roll_orchid: orchid::OrchidState,
    pub synth_reso: f32,
    pub synth_mod_rate: f32,
    pub synth_mod_depth: f32,
    pub synth_attack: f32,
    pub synth_wave: SynthWave,
    pub synth_sub: f32,
    pub synth_filter_env: f32,
    pub synth_drive: f32,
    pub synth_lfo_target: LfoTarget,
    pub synth_glide: f32,
    pub synth_mono: bool,
    pub chord_root: i32,
    pub chord_quality: ChordQuality,
    pub chord_held_ui: bool,
    pub last_strummed_string: Option<usize>,
    pub string_flash: [f32; STRUM_STRINGS],
    pub synth_vol: f32,
    pub synth_rel: f32,
    pub synth_color: f32,
    pub synth_detune: f32,
    pub drum_active_slot: usize,
    pub drum_slot_presets: [DrumPreset; DRUM_BANKS],
    pub drum_slot_patterns: [[[u8; DRUM_STEPS]; DRUM_VOICES]; DRUM_BANKS],
    pub drum_preset: DrumPreset,
    pub drum_pattern: [[u8; DRUM_STEPS]; DRUM_VOICES],
    pub drum_tone: f32,
    pub drum_swing: f32,
    pub drum_vol: f32,
    pub drum_kit_mode: DrumKitMode,
    pub tuner_preset: TunerPreset,
    pub tuner_locked_string: Option<usize>,
    pub tuner_smoothed_midi: Option<f32>,
    pub tuner_hold_frames: u8,
    pub bpm_ui: f32,
    pub status_msg: String,
    pub status_timer: Option<Instant>,
    pub notes_text: String,
    pub notes_zoom: f32,
    pub notes_last_tab_press: Option<Instant>,
    pub show_notes_modal: bool,
    pub show_piano_roll: bool,
    pub midi_zoom: f32,
    pub midi_base_octave: i32,
    pub midi_grid_div: u16,
    pub midi_note_len: u16,
    pub midi_drag_resize: Option<(u8, u16)>,
    pub midi_group_resize_orig: Vec<(u8, u16, u16)>,
    pub midi_group_resize_anchor_end: u16,
    pub midi_group_move_orig: Vec<crate::types::MidiNote>,
    pub midi_group_move_anchor: Option<(u8, u16)>,
    pub midi_drawing_note: Option<(u8, u16)>,
    pub midi_selected_notes: Vec<(u8, u16)>,
    pub midi_marquee_start: Option<Pos2>,
    pub midi_audition_key: Option<i32>,
    pub midi_show_chords: bool,
    pub midi_chord_tab: u8,
    pub midi_chord_root: u8,
    pub midi_chord_type: usize,
    pub midi_arp_rate: u16,
    pub midi_arp_mode: u8,
    pub midi_arp_octaves: u8,
    pub midi_arp_source_clip: Option<usize>,
    pub midi_audition_chord: Vec<i32>,
    pub renaming_track: Option<usize>,
    pub rename_track_buf: String,
    pub last_autosave_time: Instant,
    pub tracks_drop_geo: Option<TracksDropGeo>,
    pub tracks_view_start_sec: f32,
    pub tracks_follow_playhead: bool,
    pub tracks_hscroll_drag: Option<(f32, f32)>,
    pub has_crash_recovery: bool,
    pub updater: crate::updater::UpdaterHandle,
    pub update_prompt_dismissed: bool,
}

impl FihhlabApp {
    pub fn multi_clip_count(&self) -> usize {
        self.multi_selected_audio_clips.len()
            + self.multi_selected_drum_clips.len()
            + self.multi_selected_midi_clips.len()
    }

    pub fn clear_multi_clip_selection(&mut self) {
        self.multi_selected_audio_clips.clear();
        self.multi_selected_drum_clips.clear();
        self.multi_selected_midi_clips.clear();
    }

    pub fn promote_single_to_multi(&mut self) {
        if let Some(aid) = self.selected_audio_clip_id {
            if !self.multi_selected_audio_clips.contains(&aid) {
                self.multi_selected_audio_clips.push(aid);
            }
        }
        if let Some(didx) = self.selected_drum_clip_index {
            if !self.multi_selected_drum_clips.contains(&didx) {
                self.multi_selected_drum_clips.push(didx);
            }
        }
        if let Some(mid) = self.selected_midi_clip_id {
            if !self.multi_selected_midi_clips.contains(&mid) {
                self.multi_selected_midi_clips.push(mid);
            }
        }
    }

    pub fn is_audio_clip_selected(&self, id: usize) -> bool {
        self.selected_audio_clip_id == Some(id) || self.multi_selected_audio_clips.contains(&id)
    }

    pub fn is_drum_clip_selected(&self, idx: usize) -> bool {
        self.selected_drum_clip_index == Some(idx) || self.multi_selected_drum_clips.contains(&idx)
    }

    pub fn is_midi_clip_selected(&self, id: usize) -> bool {
        self.selected_midi_clip_id == Some(id) || self.multi_selected_midi_clips.contains(&id)
    }

    pub fn start_group_loop(&mut self, anchor_end_sample: usize) {
        let a_orig: Vec<(usize, usize)> = self
            .multi_selected_audio_clips
            .iter()
            .filter_map(|&id| {
                self.telemetry
                    .audio_clips
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| (c.id, c.repeats.max(1)))
            })
            .collect();
        let d_orig: Vec<(usize, usize)> = self
            .multi_selected_drum_clips
            .iter()
            .filter_map(|&idx| {
                self.telemetry
                    .drum_clips
                    .get(idx)
                    .map(|c| (idx, c.length_bars.max(1)))
            })
            .collect();
        let m_orig: Vec<(usize, usize)> = self
            .multi_selected_midi_clips
            .iter()
            .filter_map(|&id| {
                self.telemetry
                    .midi_clips
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| (c.id, c.repeats.max(1)))
            })
            .collect();
        self.group_loop_anchor = Some((anchor_end_sample, a_orig, d_orig, m_orig));
    }

    pub fn start_group_move(&mut self, anchor_sample: usize) {
        let a_orig: Vec<(usize, usize, usize)> = self
            .multi_selected_audio_clips
            .iter()
            .filter_map(|&id| {
                self.telemetry
                    .audio_clips
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| (c.id, c.track, c.timeline_start))
            })
            .collect();
        let d_orig: Vec<(usize, usize, usize)> = self
            .multi_selected_drum_clips
            .iter()
            .filter_map(|&idx| {
                self.telemetry
                    .drum_clips
                    .get(idx)
                    .map(|c| (idx, c.track, c.start_bar))
            })
            .collect();
        let m_orig: Vec<(usize, usize, usize)> = self
            .multi_selected_midi_clips
            .iter()
            .filter_map(|&id| {
                self.telemetry
                    .midi_clips
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| (c.id, c.track, c.start_bar))
            })
            .collect();
        self.group_move_anchor = Some((anchor_sample, a_orig, d_orig, m_orig));
    }

    pub fn theme_for(mode: UiThemeMode) -> UiTheme {
        match mode {
            UiThemeMode::Dark => UiTheme {
                dark: true,
                chassis: Color32::from_rgb(18, 20, 26),
                chassis_border: Color32::from_rgb(48, 52, 64),
                panel: Color32::from_rgb(24, 26, 34),
                panel_border: Color32::from_rgb(56, 60, 74),
                surface: Color32::from_rgb(8, 10, 14),
                surface_alt: Color32::from_rgb(15, 17, 23),
                grid_line: Color32::from_rgb(34, 37, 46),
                text_primary: Color32::from_rgb(236, 240, 246),
                text_muted: Color32::from_rgb(148, 154, 168),
                modal_bg: Color32::from_rgb(15, 17, 23),
                modal_hdr: Color32::from_rgb(22, 25, 34),
                key_white: Color32::from_rgb(218, 222, 230),
                key_black: Color32::from_rgb(24, 26, 32),
            },
            UiThemeMode::Light => UiTheme {
                dark: false,
                chassis: Color32::from_rgb(226, 229, 235),
                chassis_border: Color32::from_rgb(166, 172, 182),
                panel: Color32::from_rgb(242, 244, 248),
                panel_border: Color32::from_rgb(182, 188, 198),
                surface: Color32::from_rgb(252, 253, 255),
                surface_alt: Color32::from_rgb(235, 238, 244),
                grid_line: Color32::from_rgb(212, 217, 226),
                text_primary: Color32::from_rgb(24, 27, 34),
                text_muted: Color32::from_rgb(94, 102, 116),
                modal_bg: Color32::from_rgb(246, 248, 251),
                modal_hdr: Color32::from_rgb(232, 235, 242),
                key_white: Color32::from_rgb(248, 249, 252),
                key_black: Color32::from_rgb(38, 41, 48),
            },
            UiThemeMode::Field => UiTheme {
                dark: true,
                chassis: Color32::from_rgb(66, 70, 78),
                chassis_border: Color32::from_rgb(98, 104, 116),
                panel: Color32::from_rgb(80, 85, 95),
                panel_border: Color32::from_rgb(112, 118, 130),
                surface: Color32::from_rgb(44, 48, 56),
                surface_alt: Color32::from_rgb(56, 61, 70),
                grid_line: Color32::from_rgb(76, 82, 94),
                text_primary: Color32::from_rgb(242, 245, 249),
                text_muted: Color32::from_rgb(186, 192, 204),
                modal_bg: Color32::from_rgb(56, 60, 68),
                modal_hdr: Color32::from_rgb(70, 75, 85),
                key_white: Color32::from_rgb(232, 235, 240),
                key_black: Color32::from_rgb(30, 33, 40),
            },
            UiThemeMode::Wii => UiTheme {
                dark: false,
                chassis: Color32::from_rgb(232, 236, 241),
                chassis_border: Color32::from_rgb(162, 198, 218),
                panel: Color32::from_rgb(248, 250, 253),
                panel_border: Color32::from_rgb(76, 198, 240),
                surface: Color32::from_rgb(254, 255, 255),
                surface_alt: Color32::from_rgb(236, 243, 249),
                grid_line: Color32::from_rgb(208, 224, 238),
                text_primary: Color32::from_rgb(56, 68, 82),
                text_muted: Color32::from_rgb(112, 128, 146),
                modal_bg: Color32::from_rgb(246, 249, 253),
                modal_hdr: Color32::from_rgb(232, 244, 252),
                key_white: Color32::from_rgb(254, 255, 255),
                key_black: Color32::from_rgb(66, 82, 102),
            },
        }
    }

    pub fn theme(&self) -> UiTheme {
        Self::theme_for(self.theme_mode)
    }

    pub fn draw_fish_badge(p: &egui::Painter, rect: Rect) {
        p.rect_filled(rect, 14.0, Color32::from_rgb(16, 18, 22));
        p.rect_stroke(rect, 14.0, Stroke::new(1.5, TE_ORANGE), egui::StrokeKind::Inside);
        let c = rect.center();
        let s = rect.width() / 64.0;
        // Tail
        p.add(egui::Shape::convex_polygon(
            vec![
                Pos2::new(c.x - 10.0 * s, c.y),
                Pos2::new(c.x - 22.0 * s, c.y - 11.0 * s),
                Pos2::new(c.x - 22.0 * s, c.y + 11.0 * s),
            ],
            TE_ORANGE,
            Stroke::NONE,
        ));
        // Body
        p.circle_filled(Pos2::new(c.x + 3.0 * s, c.y), 13.5 * s, TE_ORANGE);
        p.circle_filled(Pos2::new(c.x + 11.0 * s, c.y), 10.5 * s, TE_ORANGE);
        // Eye
        p.circle_filled(Pos2::new(c.x + 11.5 * s, c.y - 3.0 * s), 3.6 * s, Color32::WHITE);
        p.circle_filled(Pos2::new(c.x + 12.2 * s, c.y - 3.0 * s), 1.8 * s, Color32::from_rgb(16, 18, 22));
    }

    pub fn set_banner(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
        self.status_timer = Some(Instant::now());
    }

    pub fn switch_tab(&mut self, next_tab: ScreenTab) {
        if self.current_tab != next_tab {
            if self.current_tab == ScreenTab::Synth {
                if self.chord_held_ui {
                    self.chord_held_ui = false;
                    let _ = self.cmd_tx.push(TransportCmd::SetChord {
                        root_midi: self.chord_root,
                        quality: self.chord_quality,
                        held: false,
                    });
                }
                for m in 0..128usize {
                    if self.poly_notes_down[m] {
                        self.poly_notes_down[m] = false;
                        let _ = self.cmd_tx.push(TransportCmd::SynthNoteOff(m as i32));
                    }
                }
                let mut orchid_offs = Vec::new();
                self.orchid.release_all(&mut orchid_offs);
                for m in orchid_offs {
                    let _ = self.cmd_tx.push(TransportCmd::SynthNoteOff(m));
                }
            }
            self.current_tab = next_tab;
            let _ = self
                .cmd_tx
                .push(TransportCmd::SetSynthFocus(next_tab == ScreenTab::Synth));
            let _ = self
                .cmd_tx
                .push(TransportCmd::SetDrumsFocus(next_tab == ScreenTab::Drums));
            let _ = self
                .cmd_tx
                .push(TransportCmd::SetTunerFocus(next_tab == ScreenTab::Tuner));
        }
    }

    pub fn scan_fihh_projects(&mut self) {
        self.available_fihh_files.clear();
        let dir = projects_dir();
        let mut items_with_time: Vec<(String, std::time::SystemTime)> = Vec::new();

        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                if let Some(name) = entry.file_name().to_str() {
                    if name.starts_with('.') {
                        continue;
                    }
                    if path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map_or(false, |e| e.eq_ignore_ascii_case("fihh"))
                    {
                        let mtime = entry
                            .metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(std::time::UNIX_EPOCH);
                        items_with_time.push((name.to_string(), mtime));
                    }
                }
            }
        }
        items_with_time.sort_by(|a, b| b.1.cmp(&a.1));
        self.available_fihh_files = items_with_time.into_iter().map(|(n, _)| n).collect();
    }

    pub fn scan_importable_audio(&mut self) {
        self.available_import_files.clear();
        let home_path = home_dir();
        let search_dirs = [
            projects_dir(),
            home_path.join("Music"),
            home_path.join("Música"),
            home_path.join("Downloads"),
            home_path.join("Descargas"),
        ];

        for dir in search_dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_file() {
                        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                            let low = ext.to_lowercase();
                            if matches!(
                                low.as_str(),
                                "wav" | "mp3" | "ogg" | "oga" | "flac" | "m4a" | "mp4" | "aac" | "alac" | "aiff" | "aif" | "aifc" | "caf" | "webm" | "mkv" | "mka" | "opus" | "wma"
                            ) {
                                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                                    let full = path.to_string_lossy().to_string();
                                    if !self.available_import_files.iter().any(|(_, p)| p == &full) {
                                        self.available_import_files.push((name.to_string(), full));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn check_name_collision(&self, raw_name: &str) -> Option<String> {
        let trimmed = raw_name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let stripped = if trimmed.len() >= 5 && trimmed[trimmed.len() - 5..].eq_ignore_ascii_case(".fihh") {
            &trimmed[..trimmed.len() - 5]
        } else {
            trimmed
        };
        let safe = crate::types::sanitize_filename(stripped, "untitled");
        let target_fname = format!("{}.fihh", safe);
        let is_same_open = self
            .telemetry
            .current_project_file
            .as_deref()
            .map(|cur| {
                if cfg!(target_os = "windows") {
                    cur.eq_ignore_ascii_case(&target_fname)
                } else {
                    cur == target_fname
                }
            })
            .unwrap_or(false);
        if is_same_open {
            return None;
        }
        if projects_dir().join(&target_fname).exists() {
            Some(target_fname)
        } else {
            None
        }
    }

    pub fn setup_pixel_font(ctx: &egui::Context) {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            "pixel_font".to_owned(),
            std::sync::Arc::new(FontData::from_static(include_bytes!("../../assets/pixel.ttf"))),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "pixel_font".to_owned());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "pixel_font".to_owned());
        ctx.set_fonts(fonts);

        // Refined pro studio spacing & slim scrollbars across both light & dark themes
        ctx.all_styles_mut(|st| {
            st.spacing.button_padding = Vec2::new(7.0, 3.0);
            st.spacing.item_spacing = Vec2::new(6.0, 5.0);
            st.spacing.scroll = egui::style::ScrollStyle::thin();
            st.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(5);
            st.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(5);
            st.visuals.widgets.active.corner_radius = egui::CornerRadius::same(5);
            st.visuals.window_corner_radius = egui::CornerRadius::same(8);
            st.visuals.menu_corner_radius = egui::CornerRadius::same(6);
        });
    }

    pub fn note_name(midi: i32) -> &'static str {
        match midi.rem_euclid(12) {
            0 => "C",
            1 => "C#",
            2 => "D",
            3 => "D#",
            4 => "E",
            5 => "F",
            6 => "F#",
            7 => "G",
            8 => "G#",
            9 => "A",
            10 => "A#",
            _ => "B",
        }
    }

    pub fn note_with_octave(midi: i32) -> String {
        let oct = (midi / 12) - 1;
        format!("{}{}", Self::note_name(midi), oct)
    }

    pub fn refresh_audio_ports(&mut self) {
        let (inputs, outputs) = self.audio_router.refresh_ports();
        self.available_inputs = inputs;
        self.available_outputs = outputs;
        if !self.available_inputs.iter().any(|p| p == &self.selected_input) {
            self.selected_input = self.available_inputs.first().cloned().unwrap_or_default();
        }
        if !self.available_outputs.iter().any(|p| p == &self.selected_out_l) {
            self.selected_out_l = self.available_outputs.first().cloned().unwrap_or_default();
        }
        #[cfg(target_os = "windows")]
        {
            self.selected_out_r = self.selected_out_l.clone();
        }
        #[cfg(not(target_os = "windows"))]
        if !self.available_outputs.iter().any(|p| p == &self.selected_out_r) {
            self.selected_out_r = self
                .available_outputs
                .get(1)
                .or_else(|| self.available_outputs.first())
                .cloned()
                .unwrap_or_default();
        }
        self.buffer_size = self.audio_router.current_buffer_size();
        self.sample_rate = self.audio_router.current_sample_rate();
    }

    pub fn save_user_settings(&self) {
        crate::audio_io::SavedAudioSettings {
            use_asio: self.audio_router.current_backend_is_asio(),
            input: self.selected_input.clone(),
            out_l: self.selected_out_l.clone(),
            out_r: self.selected_out_r.clone(),
            buffer_size: self.buffer_size,
            dark_mode: self.theme_mode.is_dark(),
            theme_mode: self.theme_mode.to_u8(),
            metro_volume: self.metro_volume,
            metro_sound: self.metro_sound,
            count_in_bars: self.count_in_bars,
            input_gain: self.input_gain_ui,
            ui_scale: self.ui_scale,
        }
        .save();
    }

    pub fn apply_audio_routing(&mut self) {
        #[cfg(target_os = "windows")]
        {
            self.selected_out_r = self.selected_out_l.clone();
        }
        match self.audio_router.apply_routing_and_buffer(
            &self.available_inputs,
            &self.available_outputs,
            &self.selected_input,
            &self.selected_out_l,
            &self.selected_out_r,
            self.buffer_size,
        ) {
            Ok(()) => {
                self.sample_rate = self.audio_router.current_sample_rate();
                self.set_banner(&format!("I/O & BUFFER {} APPLIED & SAVED", self.buffer_size));
            }
            Err(e) => self.set_banner(&e),
        }
        self.save_user_settings();
    }

    fn render_buffer_size_selector(&mut self, ui: &mut egui::Ui) {
        if AudioRouter::supports_asio() {
            let is_asio = self.audio_router.current_backend_is_asio();
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("DRIVER")
                        .monospace()
                        .size(10.0)
                        .color(TE_CYAN),
                );
                if Self::te_button(ui, "WASAPI", !is_asio, TE_CYAN).clicked() && is_asio {
                    self.audio_router.set_backend_asio(false);
                    self.refresh_audio_ports();
                    self.save_user_settings();
                    self.set_banner("DRIVER: WASAPI (SAVED)");
                }
                if Self::te_button(ui, "ASIO", is_asio, TE_MINT).clicked() && !is_asio {
                    self.audio_router.set_backend_asio(true);
                    self.refresh_audio_ports();
                    self.save_user_settings();
                    if self.audio_router.current_backend_is_asio() {
                        self.set_banner("DRIVER: ASIO");
                    } else {
                        self.set_banner("NO ASIO DRIVER FOUND (USING WASAPI)");
                    }
                }
                if is_asio {
                    if self.audio_router.is_asio_paused() {
                        if Self::te_button(ui, "RESUME ASIO", true, TE_MINT).clicked() {
                            self.audio_router.resume_asio();
                            self.set_banner("ASIO RESUMED");
                        }
                    } else if Self::te_button(ui, "PANEL", false, TE_AMBER)
                        .on_hover_text("Pauses ASIO to unlock devices in ASIO4ALL")
                        .clicked()
                    {
                        self.audio_router.open_asio_control_panel();
                        self.set_banner("ASIO PAUSED — PICK DEVICES, THEN CLICK RESUME ASIO");
                    }
                }
            });
            ui.add_space(8.0);
        }

        let is_asio_active = AudioRouter::supports_asio() && self.audio_router.current_backend_is_asio();
        if is_asio_active {
            let live_buf = self.audio_router.current_buffer_size().max(16);
            let live_sr = self.audio_router.current_sample_rate().max(8000.0);
            self.buffer_size = live_buf;
            self.sample_rate = live_sr;
            let latency_ms = (live_buf as f32 / live_sr) * 1000.0;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("ASIO BUFFER: {} SAMPLES", live_buf))
                        .monospace()
                        .size(10.0)
                        .color(TE_MINT),
                );
                ui.label(
                    egui::RichText::new(format!("~{:.1} ms @ {} Hz", latency_ms, live_sr as u32))
                        .monospace()
                        .size(10.0)
                        .color(Color32::from_rgb(160, 165, 175)),
                );
            });
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new("SET BUFFER & DEVICES INSIDE ASIO PANEL")
                    .monospace()
                    .size(8.5)
                    .color(Color32::from_rgb(130, 136, 148)),
            );
        } else {
            let latency_ms = (self.buffer_size as f32 / self.sample_rate.max(1.0)) * 1000.0;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("BUFFER SIZE (SAMPLES)")
                        .monospace()
                        .size(10.0)
                        .color(TE_AMBER),
                );
                ui.label(
                    egui::RichText::new(format!("~{:.1} ms @ {} Hz", latency_ms, self.sample_rate as u32))
                        .monospace()
                        .size(10.0)
                        .color(Color32::from_rgb(160, 165, 175)),
                );
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for &sz in &[64usize, 128, 256, 512, 1024, 2048] {
                    if Self::te_button(ui, &sz.to_string(), self.buffer_size == sz, TE_AMBER).clicked() {
                        self.buffer_size = sz;
                        let _ = self.audio_router.set_buffer_size(sz);
                        self.save_user_settings();
                    }
                }
            });
        }
    }

    pub fn draw_vertical_led_meter(p: &egui::Painter, rect: Rect, level: f32, segments: usize) {
        let lvl = if level <= 0.0001 {
            0.0
        } else {
            let db = 20.0 * level.log10();
            ((db + 48.0) / 48.0).clamp(0.0, 1.0)
        };
        let segs = segments.clamp(4, 16);
        let gap = 1.5f32;
        let total_h = rect.height().max(8.0);
        let seg_h = ((total_h - gap * (segs as f32 - 1.0)) / segs as f32).max(1.5);
        p.rect_filled(rect.expand(1.0), 2.0, Color32::from_rgb(16, 18, 23));
        if lvl <= 0.001 {
            return;
        }
        let lit_count = ((lvl * segs as f32 + 0.65).floor() as usize).min(segs);
        for s in 0..lit_count {
            let norm_mid = (s as f32 + 0.5) / segs as f32;
            let y1 = rect.bottom() - (s as f32) * (seg_h + gap);
            let y0 = y1 - seg_h;
            let seg_r = Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1));
            let col = if norm_mid >= 0.90 {
                Color32::from_rgb(255, 58, 72)
            } else if norm_mid >= 0.72 {
                Color32::from_rgb(255, 155, 36)
            } else {
                Color32::from_rgb(60, 225, 120)
            };
            p.rect_filled(seg_r, 0.0, col);
        }
    }

    pub fn te_transport_icon_button(
        ui: &mut egui::Ui,
        kind: &str,
        active: bool,
        led_color: Color32,
    ) -> egui::Response {
        let is_dark = ui.visuals().dark_mode;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(30.0, 22.0), Sense::click());
        let pressed = resp.is_pointer_button_down_on();
        let fill = if active || pressed {
            led_color
        } else if is_dark {
            if resp.hovered() {
                Color32::from_rgb(44, 48, 58)
            } else {
                Color32::from_rgb(30, 33, 41)
            }
        } else if resp.hovered() {
            Color32::from_rgb(226, 230, 237)
        } else {
            Color32::from_rgb(242, 244, 248)
        };
        let border = if active || pressed {
            led_color
        } else if is_dark {
            if resp.hovered() {
                Color32::from_rgb(84, 92, 108)
            } else {
                Color32::from_rgb(56, 61, 74)
            }
        } else {
            Color32::from_rgb(184, 190, 200)
        };
        let fg = if active || pressed {
            Color32::from_rgb(12, 14, 18)
        } else if is_dark {
            Color32::from_rgb(224, 228, 236)
        } else {
            Color32::from_rgb(28, 30, 36)
        };
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 5.5, fill);
        if !active && !pressed {
            let sheen = if is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 18)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 160)
            };
            p.line_segment(
                [Pos2::new(rect.left() + 4.0, rect.top() + 1.0), Pos2::new(rect.right() - 4.0, rect.top() + 1.0)],
                Stroke::new(1.0, sheen),
            );
        }
        p.rect_stroke(rect, 5.5, Stroke::new(1.0, border), egui::StrokeKind::Inside);

        let c = rect.center();
        match kind {
            "REW" => {
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(c.x - 4.5, c.y), Vec2::new(2.0, 9.0)),
                    0.5,
                    fg,
                );
                p.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(c.x - 2.5, c.y),
                        Pos2::new(c.x + 5.0, c.y - 4.5),
                        Pos2::new(c.x + 5.0, c.y + 4.5),
                    ],
                    fg,
                    Stroke::NONE,
                ));
            }
            "BACK" => {
                for ox in [-3.5f32, 2.0f32] {
                    p.add(egui::Shape::convex_polygon(
                        vec![
                            Pos2::new(c.x + ox - 3.0, c.y),
                            Pos2::new(c.x + ox + 2.5, c.y - 4.0),
                            Pos2::new(c.x + ox + 2.5, c.y + 4.0),
                        ],
                        fg,
                        Stroke::NONE,
                    ));
                }
            }
            "FWD" => {
                for ox in [-2.0f32, 3.5f32] {
                    p.add(egui::Shape::convex_polygon(
                        vec![
                            Pos2::new(c.x + ox + 3.0, c.y),
                            Pos2::new(c.x + ox - 2.5, c.y - 4.0),
                            Pos2::new(c.x + ox - 2.5, c.y + 4.0),
                        ],
                        fg,
                        Stroke::NONE,
                    ));
                }
            }
            "PLAY" => {
                p.add(egui::Shape::convex_polygon(
                    vec![
                        Pos2::new(c.x - 3.5, c.y - 5.0),
                        Pos2::new(c.x + 5.5, c.y),
                        Pos2::new(c.x - 3.5, c.y + 5.0),
                    ],
                    fg,
                    Stroke::NONE,
                ));
            }
            "PAUSE" => {
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(c.x - 2.8, c.y), Vec2::new(2.8, 9.5)),
                    0.8,
                    fg,
                );
                p.rect_filled(
                    Rect::from_center_size(Pos2::new(c.x + 2.8, c.y), Vec2::new(2.8, 9.5)),
                    0.8,
                    fg,
                );
            }
            "STOP" => {
                p.rect_filled(Rect::from_center_size(c, Vec2::new(9.0, 9.0)), 1.0, fg);
            }
            _ => {}
        }

        if resp.has_focus() {
            resp.surrender_focus();
        }
        resp
    }

    pub fn te_button(ui: &mut egui::Ui, label: &str, active: bool, led_color: Color32) -> egui::Response {
        let is_dark = ui.visuals().dark_mode;
        let is_wii = !is_dark && ui.visuals().panel_fill == Color32::from_rgb(232, 236, 241);
        let fill = if active {
            if is_wii { Color32::from_rgb(36, 186, 238) } else { led_color }
        } else if is_dark {
            Color32::from_rgb(30, 33, 41)
        } else if is_wii {
            Color32::from_rgb(248, 251, 254)
        } else {
            Color32::from_rgb(242, 244, 248)
        };
        let border = if active {
            if is_wii { Color32::from_rgb(16, 158, 214) } else { led_color }
        } else if is_dark {
            Color32::from_rgb(58, 63, 76)
        } else if is_wii {
            Color32::from_rgb(92, 198, 238)
        } else {
            Color32::from_rgb(184, 190, 200)
        };
        let text_col = if active {
            if is_wii { Color32::WHITE } else { Color32::from_rgb(12, 14, 18) }
        } else if is_dark {
            Color32::from_rgb(224, 228, 236)
        } else if is_wii {
            Color32::from_rgb(58, 72, 88)
        } else {
            Color32::from_rgb(26, 28, 34)
        };
        let btn = egui::Button::new(egui::RichText::new(label).monospace().size(10.5).color(text_col))
            .fill(fill)
            .stroke(Stroke::new(if is_wii { 1.6 } else { 1.0 }, border))
            .corner_radius(if is_wii { 12.0 } else { 5.5 });
        let resp = ui.add(btn);
        let rect = resp.rect;
        let p = ui.painter_at(rect);
        if is_wii {
            // Iconic Wii Menu glossy pill top reflection + cyan hover halo
            let glass_top = Rect::from_min_max(
                Pos2::new(rect.left() + 2.5, rect.top() + 1.2),
                Pos2::new(rect.right() - 2.5, rect.center().y),
            );
            p.rect_filled(
                glass_top,
                egui::CornerRadius { nw: 8, ne: 8, sw: 2, se: 2 },
                Color32::from_rgba_unmultiplied(255, 255, 255, if active { 64 } else { 145 }),
            );
            if resp.hovered() {
                p.rect_stroke(
                    rect,
                    10.0,
                    Stroke::new(1.8, Color32::from_rgb(52, 190, 237)),
                    egui::StrokeKind::Inside,
                );
            }
        } else if !active {
            if resp.hovered() {
                p.rect_stroke(
                    rect,
                    5.5,
                    Stroke::new(
                        1.0,
                        if is_dark {
                            Color32::from_rgb(94, 102, 118)
                        } else {
                            Color32::from_rgb(132, 140, 154)
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
            }
            let sheen = if is_dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 16)
            } else {
                Color32::from_rgba_unmultiplied(255, 255, 255, 150)
            };
            p.line_segment(
                [Pos2::new(rect.left() + 4.0, rect.top() + 1.0), Pos2::new(rect.right() - 4.0, rect.top() + 1.0)],
                Stroke::new(1.0, sheen),
            );
        }
        if resp.has_focus() {
            resp.surrender_focus();
        }
        resp
    }

    pub fn rotary_knob(
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        accent: Color32,
        enabled: bool,
        size: f32,
    ) -> bool {
        let mut changed = false;
        let active_col = if enabled { accent } else { Color32::from_gray(90) };

        ui.vertical_centered(|ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::drag());
            if response.dragged() {
                let delta = -response.drag_delta().y * ((max - min) / 140.0);
                *value = (*value + delta).clamp(min, max);
                changed = true;
            }
            if response.double_clicked() {
                *value = if min < 1.0 && max > 1.0 { 1.0 } else { min };
                changed = true;
            }

            let p = ui.painter_at(rect);
            let center = rect.center();
            let radius = size * 0.42;
            let norm = ((*value - min) / (max - min)).clamp(0.0, 1.0);

            p.circle_filled(center, radius * 0.74, Color32::from_rgb(232, 234, 238));
            p.circle_stroke(center, radius * 0.74, Stroke::new(1.5, Color32::from_gray(60)));

            let start_angle = PI * 0.75;
            let sweep = PI * 1.5;
            let segments = 32;
            for s in 0..segments {
                let t0 = s as f32 / segments as f32;
                let t1 = (s + 1) as f32 / segments as f32;
                let a0 = start_angle + t0 * sweep;
                let a1 = start_angle + t1 * sweep;
                let p0 = Pos2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius);
                let p1 = Pos2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius);
                let col = if t1 <= norm { active_col } else { Color32::from_gray(50) };
                p.line_segment([p0, p1], Stroke::new(3.2, col));
            }

            let cur_angle = start_angle + norm * sweep;
            let ind_start = Pos2::new(
                center.x + cur_angle.cos() * (radius * 0.22),
                center.y + cur_angle.sin() * (radius * 0.22),
            );
            let ind_end = Pos2::new(
                center.x + cur_angle.cos() * (radius * 0.72),
                center.y + cur_angle.sin() * (radius * 0.72),
            );
            p.line_segment([ind_start, ind_end], Stroke::new(2.5, active_col));

            ui.label(egui::RichText::new(label).monospace().size(9.5).color(Color32::from_gray(200)));
            ui.label(
                egui::RichText::new(format!("{:.0}%", norm * 100.0))
                    .monospace()
                    .size(10.5)
                    .color(active_col),
            );
        });
        changed
    }

    fn analyze_tuner_buffer(buf: &[f32; 2048], sample_rate: f32) -> (f32, f32) {
        let n = buf.len();
        let rms = (buf.iter().map(|s| s * s).sum::<f32>() / n as f32).sqrt();
        if rms < 0.005 {
            return (0.0, -1.0);
        }

        let w = n / 2; // 1024 samples window
        let min_lag = (sample_rate / 1100.0).max(16.0) as usize;
        let max_lag = ((sample_rate / 40.0) as usize).min(w - 2);
        if max_lag <= min_lag + 2 {
            return (0.0, -1.0);
        }

        // YIN difference function + cumulative mean normalized difference (CMNDF)
        let mut cmndf = [1.0f32; 1024];
        let mut running_sum = 0.0f32;
        for lag in 1..=max_lag {
            let mut diff_sum = 0.0f32;
            for j in 0..w {
                let d = buf[j] - buf[j + lag];
                diff_sum += d * d;
            }
            running_sum += diff_sum;
            cmndf[lag] = if running_sum > 1e-9 {
                diff_sum * (lag as f32) / running_sum
            } else {
                1.0
            };
        }

        let threshold = 0.16f32;
        let mut best_lag = 0usize;
        let mut lag = min_lag;
        while lag <= max_lag {
            if cmndf[lag] < threshold {
                while lag + 1 <= max_lag && cmndf[lag + 1] < cmndf[lag] {
                    lag += 1;
                }
                best_lag = lag;
                break;
            }
            lag += 1;
        }

        if best_lag == 0 {
            let mut min_val = 0.35f32;
            for l in min_lag..=max_lag {
                if cmndf[l] < min_val {
                    min_val = cmndf[l];
                    best_lag = l;
                }
            }
        }

        if best_lag <= min_lag || best_lag >= max_lag {
            return (0.0, -1.0);
        }

        let y0 = cmndf[best_lag - 1];
        let y1 = cmndf[best_lag];
        let y2 = cmndf[best_lag + 1];
        let denom = y0 - 2.0 * y1 + y2;
        let delta = if denom.abs() > 1e-6 {
            (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        let refined_lag = (best_lag as f32 + delta).max(1.0);
        let freq = sample_rate / refined_lag;
        let midi_f = 69.0 + 12.0 * (freq / 440.0).log2();

        (freq, midi_f)
    }

    pub fn draw_tuner_console(&mut self, ui: &mut egui::Ui, height: f32) {
        if (ui.ctx().zoom_factor() - self.ui_scale).abs() > 0.01 {
            ui.ctx().set_zoom_factor(self.ui_scale);
        }

        let th = self.theme();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, th.panel);
        p.rect_stroke(
            rect,
            10.0,
            Stroke::new(1.5, th.panel_border),
            egui::StrokeKind::Inside,
        );

        let oled = rect.shrink(14.0);
        p.rect_filled(oled, 8.0, th.surface);
        p.rect_stroke(
            oled,
            8.0,
            Stroke::new(1.0, th.grid_line),
            egui::StrokeKind::Inside,
        );

        let (raw_freq, raw_midi) = Self::analyze_tuner_buffer(&self.telemetry.tuner_samples, self.sample_rate);
        let raw_has_signal = raw_midi > 0.0 && raw_freq > 20.0;

        if raw_has_signal {
            self.tuner_hold_frames = 12;
            let smoothed = match self.tuner_smoothed_midi {
                Some(prev) if (raw_midi - prev).abs() < 1.2 => prev * 0.75 + raw_midi * 0.25,
                _ => raw_midi,
            };
            self.tuner_smoothed_midi = Some(smoothed);
        } else if self.tuner_hold_frames > 0 {
            self.tuner_hold_frames -= 1;
        } else {
            self.tuner_smoothed_midi = None;
        }

        let (has_signal, midi_f, tuner_freq) = if let Some(sm) = self.tuner_smoothed_midi {
            (true, sm, 440.0 * 2.0f32.powf((sm - 69.0) / 12.0))
        } else {
            (false, -1.0, 0.0)
        };

        let strings = self.tuner_preset.strings();
        let mut active_string_idx: Option<usize> = None;

        let (display_midi, target_midi, cents, target_label) = if strings.is_empty() {
            if has_signal {
                let mr = midi_f.round() as i32;
                let c = ((midi_f - mr as f32) * 100.0).clamp(-50.0, 50.0);
                (mr, mr, c, "CHROMATIC".to_string())
            } else {
                (-1, -1, 0.0, "CHROMATIC".to_string())
            }
        } else {
            let chosen_idx = if let Some(locked) = self.tuner_locked_string {
                locked.min(strings.len() - 1)
            } else if has_signal {
                strings
                    .iter()
                    .enumerate()
                    .min_by(|(_, (_, m_a)), (_, (_, m_b))| {
                        (midi_f - *m_a as f32)
                            .abs()
                            .partial_cmp(&(midi_f - *m_b as f32).abs())
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            } else {
                0
            };

            if has_signal || self.tuner_locked_string.is_some() {
                active_string_idx = Some(chosen_idx);
            }
            let (str_num, t_midi) = strings[chosen_idx];
            let det_midi = if has_signal {
                midi_f.round() as i32
            } else {
                t_midi
            };
            let c = if has_signal {
                ((midi_f - t_midi as f32) * 100.0).clamp(-50.0, 50.0)
            } else {
                0.0
            };
            let lock_tag = if self.tuner_locked_string.is_some() {
                " [LOCKED]"
            } else {
                " [AUTO]"
            };
            let playing_tag = if has_signal {
                format!("PLAYING {} -> ", Self::note_with_octave(det_midi))
            } else {
                String::new()
            };
            (
                det_midi,
                t_midi,
                c,
                format!("{}STR {} ({}){}", playing_tag, str_num, Self::note_with_octave(t_midi), lock_tag),
            )
        };

        let in_tune = has_signal && cents.abs() <= 4.0 && display_midi == target_midi;
        let accent = if !has_signal {
            Color32::from_gray(110)
        } else if in_tune {
            TE_MINT
        } else if cents.abs() <= 15.0 {
            TE_AMBER
        } else {
            TE_CORAL
        };

        let top_bar = Rect::from_min_size(
            Pos2::new(oled.left() + 14.0, oled.top() + 10.0),
            Vec2::new(oled.width() - 28.0, 28.0),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(top_bar), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("TUNING:")
                        .monospace()
                        .size(10.5)
                        .color(th.text_muted),
                );
                egui::ComboBox::from_id_salt("tuner_preset_combo")
                    .selected_text(
                        egui::RichText::new(self.tuner_preset.label())
                            .monospace()
                            .size(10.5)
                            .color(th.text_primary),
                    )
                    .width(195.0)
                    .show_ui(ui, |ui| {
                        let mut last_cat = "";
                        for tp in TunerPreset::ALL {
                            if tp.category() != last_cat {
                                if !last_cat.is_empty() {
                                    ui.separator();
                                }
                                last_cat = tp.category();
                                ui.label(
                                    egui::RichText::new(last_cat)
                                        .monospace()
                                        .size(9.0)
                                        .color(TE_AMBER),
                                );
                            }
                            if ui.selectable_label(self.tuner_preset == tp, tp.label()).clicked() {
                                self.tuner_preset = tp;
                                self.tuner_locked_string = None;
                            }
                        }
                    });

                ui.add_space(4.0);
                if Self::te_button(ui, "CHROM", self.tuner_preset == TunerPreset::Chromatic, TE_CYAN).clicked() {
                    self.tuner_preset = TunerPreset::Chromatic;
                    self.tuner_locked_string = None;
                }
                if Self::te_button(
                    ui,
                    "GTR STD",
                    self.tuner_preset == TunerPreset::GuitarStandard,
                    TE_AMBER,
                )
                .clicked()
                {
                    self.tuner_preset = TunerPreset::GuitarStandard;
                    self.tuner_locked_string = None;
                }
                if Self::te_button(ui, "DROP D", self.tuner_preset == TunerPreset::GuitarDropD, TE_ORANGE).clicked() {
                    self.tuner_preset = TunerPreset::GuitarDropD;
                    self.tuner_locked_string = None;
                }
                if Self::te_button(ui, "BASS", self.tuner_preset == TunerPreset::BassStandard, TE_MINT).clicked() {
                    self.tuner_preset = TunerPreset::BassStandard;
                    self.tuner_locked_string = None;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status_txt = if !has_signal {
                        "PLAY A STRING"
                    } else if in_tune {
                        "● IN TUNE ●"
                    } else if cents < 0.0 {
                        "TIGHTEN  >>"
                    } else {
                        "<<  LOOSEN"
                    };
                    ui.label(
                        egui::RichText::new(status_txt)
                            .monospace()
                            .size(11.5)
                            .color(accent),
                    );
                });
            });
        });

        if !strings.is_empty() {
            let strings_bar = Rect::from_min_size(
                Pos2::new(oled.left() + 14.0, oled.top() + 44.0),
                Vec2::new(oled.width() - 28.0, 34.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(strings_bar), |ui| {
                ui.horizontal(|ui| {
                    let count = strings.len() as f32;
                    let gap = 8.0;
                    let pad_w = ((strings_bar.width() - gap * (count - 1.0) - 95.0) / count).clamp(64.0, 120.0);

                    for (idx, (str_num, s_midi)) in strings.iter().enumerate() {
                        let is_active = active_string_idx == Some(idx);
                        let is_locked = self.tuner_locked_string == Some(idx);
                        let (pad_r, resp) = ui.allocate_exact_size(Vec2::new(pad_w, 30.0), Sense::click());
                        if resp.clicked() {
                            if is_locked {
                                self.tuner_locked_string = None;
                            } else {
                                self.tuner_locked_string = Some(idx);
                            }
                        }
                        let pp = ui.painter_at(pad_r);
                        let border_col = if is_active {
                            accent
                        } else if resp.hovered() {
                            TE_CYAN
                        } else {
                            th.panel_border
                        };
                        pp.rect_filled(
                            pad_r,
                            5.0,
                            if is_active {
                                Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36)
                            } else {
                                th.surface_alt
                            },
                        );
                        pp.rect_stroke(
                            pad_r,
                            5.0,
                            Stroke::new(if is_active { 1.8 } else { 1.0 }, border_col),
                            egui::StrokeKind::Inside,
                        );

                        let badge = if is_locked {
                            format!("{}* {}", str_num, Self::note_with_octave(*s_midi))
                        } else {
                            format!("{}: {}", str_num, Self::note_with_octave(*s_midi))
                        };
                        pp.text(
                            pad_r.center(),
                            egui::Align2::CENTER_CENTER,
                            badge,
                            egui::FontId::monospace(10.5),
                            if is_active { th.text_primary } else { th.text_muted },
                        );
                    }

                    if self.tuner_locked_string.is_some() {
                        if Self::te_button(ui, "AUTO", true, TE_CYAN).clicked() {
                            self.tuner_locked_string = None;
                        }
                    }
                });
            });
        }

        let cx = oled.center().x;
        let cy = oled.center().y - 4.0;

        let (note_str, oct_str, freq_str, cents_str) = if display_midi >= 0 {
            let oct = (display_midi / 12) - 1;
            (
                Self::note_name(display_midi).to_string(),
                format!("{}", oct),
                if has_signal {
                    format!("{:.1} HZ", tuner_freq)
                } else {
                    "---.- HZ".to_string()
                },
                if has_signal {
                    format!("{:+.0} CENTS", cents)
                } else {
                    "0 CENTS".to_string()
                },
            )
        } else {
            ("--".to_string(), String::new(), "---.- HZ".to_string(), "0 CENTS".to_string())
        };

        p.text(
            Pos2::new(cx, cy),
            egui::Align2::CENTER_CENTER,
            note_str.as_str(),
            egui::FontId::monospace(68.0),
            accent,
        );

        if !oct_str.is_empty() {
            p.text(
                Pos2::new(cx + 64.0, cy + 18.0),
                egui::Align2::LEFT_CENTER,
                &oct_str,
                egui::FontId::monospace(22.0),
                th.text_primary,
            );
        }

        p.text(
            Pos2::new(cx, cy + 50.0),
            egui::Align2::CENTER_CENTER,
            format!("{}   |   {}   |   {}", target_label, freq_str, cents_str),
            egui::FontId::monospace(11.5),
            th.text_primary,
        );

        let segments = 21i32;
        let half = segments / 2;
        let bar_w = (oled.width() - 80.0).min(640.0);
        let seg_gap = 6.0;
        let seg_w = ((bar_w - seg_gap * (segments - 1) as f32) / segments as f32).max(6.0);
        let start_x = cx - ((seg_w * segments as f32 + seg_gap * (segments - 1) as f32) * 0.5);
        let bar_y = oled.bottom() - 62.0;

        let active_idx = if has_signal {
            ((cents / 50.0) * half as f32).round() as i32
        } else {
            999
        };

        for idx in -half..=half {
            let i = (idx + half) as f32;
            let sx = start_x + i * (seg_w + seg_gap);
            let is_center = idx == 0;
            let seg_h = if is_center { 32.0 } else { 20.0 };
            let sy = bar_y - seg_h * 0.5;
            let seg_rect = Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(seg_w, seg_h));

            let lit = has_signal && (idx == active_idx || (in_tune && is_center));
            let col = if lit {
                if is_center {
                    TE_MINT
                } else if idx.abs() <= 3 {
                    TE_AMBER
                } else {
                    TE_CORAL
                }
            } else if is_center {
                Color32::from_rgb(38, 62, 50)
            } else {
                Color32::from_rgb(28, 30, 36)
            };

            p.rect_filled(seg_rect, 3.0, col);
        }

        let meter_w = bar_w;
        let meter_rect = Rect::from_min_size(
            Pos2::new(cx - meter_w * 0.5, oled.bottom() - 24.0),
            Vec2::new(meter_w, 7.0),
        );
        p.rect_filled(meter_rect, 3.0, Color32::from_rgb(24, 26, 32));
        let lvl = (self.telemetry.input_peak * 2.5).clamp(0.0, 1.0);
        if lvl > 0.001 {
            let fill_r = Rect::from_min_size(meter_rect.min, Vec2::new(meter_w * lvl, 7.0));
            p.rect_filled(fill_r, 3.0, TE_CYAN);
        }
    }

    pub fn send_cmd(&mut self, cmd: TransportCmd) {
        let _ = self.cmd_tx.push(cmd);
    }

    pub fn te_pill_btn(
        &self,
        ui: &mut egui::Ui,
        label: &str,
        active: bool,
        accent: Color32,
        w: f32,
        h: f32,
    ) -> egui::Response {
        let th = self.theme();
        let (fill, fg, stroke) = if active {
            (accent, Color32::from_rgb(12, 14, 18), Stroke::new(1.0, accent))
        } else {
            (th.surface, th.text_primary, Stroke::new(1.0, th.panel_border))
        };
        ui.add_sized(
            Vec2::new(w, h),
            egui::Button::new(
                egui::RichText::new(label)
                    .monospace()
                    .strong()
                    .size(9.5)
                    .color(fg),
            )
            .fill(fill)
            .stroke(stroke)
            .corner_radius(egui::CornerRadius::same(4)),
        )
    }

    pub fn is_any_modal_open(&self) -> bool {
        self.show_launcher
            || self.show_export_modal
            || self.is_exporting
            || self.show_import_modal
            || self.show_save_modal
            || self.show_load_modal
            || self.show_close_confirm
            || self.show_audio_settings
            || self.show_notes_modal
            || self.renaming_track.is_some()
            || self.pending_role_change.is_some()
            || self.show_synth_instruments_modal
            || self.show_amp_presets_modal
            || self.show_save_custom_amp
            || self.show_add_pedal_modal
            || self.pending_synth_switch.is_some()
    }

    pub fn show_styled_modal<F: FnOnce(&mut egui::Ui)>(
        ctx: &egui::Context,
        theme_mode: UiThemeMode,
        id: &str,
        title: &str,
        accent: Color32,
        width: f32,
        mut close_flag: Option<&mut bool>,
        add_contents: F,
    ) {
        let th = Self::theme_for(theme_mode);
        let dark = theme_mode.is_dark();
        let screen_rect = ctx.content_rect();
        egui::Area::new(egui::Id::unique((id, "backdrop")))
            .order(egui::Order::Middle)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    match theme_mode {
                        UiThemeMode::Dark => Color32::from_rgba_unmultiplied(6, 7, 10, 190),
                        UiThemeMode::Field => Color32::from_rgba_unmultiplied(18, 20, 25, 165),
                        UiThemeMode::Wii => Color32::from_rgba_unmultiplied(186, 200, 214, 130),
                        UiThemeMode::Light => Color32::from_rgba_unmultiplied(20, 24, 32, 110),
                    },
                );
            });

        let modal_w = width.min(screen_rect.width() - 32.0).max(260.0);
        egui::Area::new(egui::Id::unique(id))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_visuals(if dark { egui::Visuals::dark() } else { egui::Visuals::light() });
                egui::Frame::new()
                    .fill(th.modal_bg)
                    .stroke(Stroke::new(1.5, accent))
                    .corner_radius(10.0)
                    .show(ui, |ui| {
                        ui.set_width(modal_w);
                        let (hdr_r, _) = ui.allocate_exact_size(Vec2::new(modal_w, 38.0), Sense::hover());
                        let hp = ui.painter_at(hdr_r);
                        hp.rect_filled(
                            hdr_r,
                            egui::CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 },
                            th.modal_hdr,
                        );
                        hp.line_segment(
                            [Pos2::new(hdr_r.left(), hdr_r.bottom()), Pos2::new(hdr_r.right(), hdr_r.bottom())],
                            Stroke::new(1.0, th.panel_border),
                        );
                        ui.scope_builder(egui::UiBuilder::new().max_rect(hdr_r.shrink2(Vec2::new(14.0, 6.0))), |ui| {
                            ui.horizontal(|ui| {
                                let (led_r, _) = ui.allocate_exact_size(Vec2::new(8.0, 8.0), Sense::hover());
                                ui.painter().circle_filled(led_r.center(), 4.0, accent);
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new(title)
                                        .monospace()
                                        .size(12.0)
                                        .color(if dark { accent } else { th.text_primary }),
                                );
                                if let Some(ref mut flag) = close_flag {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                                            **flag = true;
                                        }
                                    });
                                }
                            });
                        });
                        egui::Frame::new()
                            .inner_margin(egui::Margin::same(16))
                            .show(ui, add_contents);
                    });
            });
    }

    pub fn draw_affinity_launcher_modal(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.content_rect();
        egui::Area::new(egui::Id::unique("launcher_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
                ui.painter().rect_filled(
                    rect,
                    0.0,
                    match self.theme_mode {
                        UiThemeMode::Dark => Color32::from_rgba_unmultiplied(6, 7, 10, 200),
                        UiThemeMode::Field => Color32::from_rgba_unmultiplied(18, 20, 25, 175),
                        UiThemeMode::Wii => Color32::from_rgba_unmultiplied(186, 200, 214, 135),
                        UiThemeMode::Light => Color32::from_rgba_unmultiplied(20, 24, 32, 115),
                    },
                );
            });

        if (ctx.zoom_factor() - self.ui_scale).abs() > 0.01 {
            ctx.set_zoom_factor(self.ui_scale);
        }

        let th = self.theme();
        let modal_w = 590.0f32.min(screen_rect.width() - 40.0);
        let modal_h = 336.0f32.min(screen_rect.height() - 40.0);

        let mut launch_tracks: Option<usize> = None;

        egui::Area::new(egui::Id::unique("affinity_launcher_modal"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
                let p = ui.painter_at(rect);

                p.rect_filled(rect, 10.0, th.modal_bg);
                p.rect_stroke(
                    rect,
                    10.0,
                    Stroke::new(1.5, th.chassis_border),
                    egui::StrokeKind::Inside,
                );

                // Minimal TE corner screws
                let screw_col = th.panel_border;
                for pt in [
                    Pos2::new(rect.left() + 8.0, rect.bottom() - 8.0),
                    Pos2::new(rect.right() - 8.0, rect.bottom() - 8.0),
                ] {
                    p.circle_stroke(pt, 2.2, Stroke::new(1.0, screw_col));
                }

                let top_bar_h = 44.0;
                let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_bar_h));
                p.rect_filled(
                    top_rect,
                    egui::CornerRadius {
                        nw: 10,
                        ne: 10,
                        sw: 0,
                        se: 0,
                    },
                    th.modal_hdr,
                );
                p.line_segment(
                    [
                        Pos2::new(rect.left(), rect.top() + top_bar_h),
                        Pos2::new(rect.right(), rect.top() + top_bar_h),
                    ],
                    Stroke::new(1.0, th.panel_border),
                );

                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(top_rect.shrink2(Vec2::new(16.0, 8.0))),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("FIHHLAB")
                                    .monospace()
                                    .size(14.0)
                                    .strong()
                                    .color(th.text_primary),
                            );
                            ui.label(
                                egui::RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                                    .monospace()
                                    .size(9.5)
                                    .color(th.text_muted),
                            );
                            ui.add_space(12.0);

                            for (tab, label, accent) in [
                                (LauncherTab::New, "NEW", TE_ORANGE),
                                (LauncherTab::Load, "LOAD", TE_CYAN),
                                (LauncherTab::Settings, "SETTINGS", TE_MINT),
                            ] {
                                let active = self.launcher_tab == tab;
                                if Self::te_button(ui, label, active, accent).clicked() {
                                    self.launcher_tab = tab;
                                    if tab == LauncherTab::Load {
                                        self.scan_fihh_projects();
                                    } else if tab == LauncherTab::Settings {
                                        self.buffer_size = self.audio_router.current_buffer_size();
                                    }
                                }
                                ui.add_space(4.0);
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                                    if self.session_started {
                                        self.show_launcher = false;
                                    } else {
                                        self.allow_quit = true;
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                }
                                match self.updater.state() {
                                    crate::updater::UpdateState::Available(info) => {
                                        ui.add_space(4.0);
                                        if Self::te_button(ui, &format!("UPDATE {}", info.tag), true, TE_MINT).clicked() {
                                            self.updater.install_and_restart_async(info);
                                        }
                                    }
                                    crate::updater::UpdateState::Downloading => {
                                        ui.add_space(6.0);
                                        ui.label(egui::RichText::new("UPDATING...").monospace().size(9.5).color(TE_AMBER));
                                    }
                                    _ => {}
                                }
                            });
                        });
                    },
                );

                let body_rect = Rect::from_min_max(
                    Pos2::new(rect.left(), rect.top() + top_bar_h),
                    rect.max,
                )
                .shrink2(Vec2::new(22.0, 18.0));

                ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
                    if self.has_crash_recovery {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(TE_AMBER.r(), TE_AMBER.g(), TE_AMBER.b(), 26))
                            .stroke(Stroke::new(1.0, TE_AMBER))
                            .corner_radius(6.0)
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("UNSAVED SESSION FOUND")
                                            .monospace()
                                            .size(9.5)
                                            .color(TE_AMBER),
                                    );
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if Self::te_button(ui, "DISCARD", false, TE_CORAL).clicked() {
                                            let _ = std::fs::remove_file(crate::types::recovery_file_path());
                                            self.has_crash_recovery = false;
                                        }
                                        if Self::te_button(ui, "RECOVER", true, TE_MINT).clicked() {
                                            let _ = self.cmd_tx.push(TransportCmd::LoadRecoverySnapshot);
                                            self.has_crash_recovery = false;
                                            self.session_started = true;
                                            self.show_launcher = false;
                                            self.switch_tab(ScreenTab::Tracks);
                                        }
                                    });
                                });
                            });
                        ui.add_space(8.0);
                    }
                    match self.launcher_tab {
                        LauncherTab::New => {
                            ui.add_space(6.0);
                            ui.columns(3, |cols| {
                                for (idx, (count, accent)) in [
                                    (4usize, TE_CYAN),
                                    (8usize, TE_AMBER),
                                    (12usize, TE_MINT),
                                ]
                                .iter()
                                .enumerate()
                                {
                                    cols[idx].vertical(|ui| {
                                        let selected = self.launcher_track_choice == *count;
                                        let (card_r, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 178.0),
                                            Sense::click(),
                                        );
                                        if resp.clicked() {
                                            self.launcher_track_choice = *count;
                                        }
                                        if resp.double_clicked() {
                                            self.launcher_track_choice = *count;
                                            launch_tracks = Some(*count);
                                        }
                                        let cp = ui.painter_at(card_r);
                                        let hovered = resp.hovered();
                                        let fill_col = if selected {
                                            Color32::from_rgba_unmultiplied(
                                                accent.r(),
                                                accent.g(),
                                                accent.b(),
                                                if th.dark { 28 } else { 36 },
                                            )
                                        } else if hovered {
                                            th.panel
                                        } else {
                                            th.surface_alt
                                        };
                                        cp.rect_filled(card_r, 8.0, fill_col);
                                        cp.rect_stroke(
                                            card_r,
                                            8.0,
                                            Stroke::new(
                                                if selected { 1.8 } else { 1.0 },
                                                if selected {
                                                    *accent
                                                } else if hovered {
                                                    th.text_muted
                                                } else {
                                                    th.panel_border
                                                },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );

                                        // Minimal TE status LED dot (top-right)
                                        cp.circle_filled(
                                            Pos2::new(card_r.right() - 12.0, card_r.top() + 12.0),
                                            3.0,
                                            if selected { *accent } else { th.grid_line },
                                        );

                                        // Minimalist hardware tape-track bar graphic
                                        let bar_zone = Rect::from_min_max(
                                            Pos2::new(card_r.left() + 24.0, card_r.top() + 26.0),
                                            Pos2::new(card_r.right() - 24.0, card_r.top() + 74.0),
                                        );
                                        let n = *count;
                                        let step_y = bar_zone.height() / (n as f32).max(1.0);
                                        let bar_h = (step_y * 0.48).clamp(1.6, 5.0);
                                        let bar_col = if selected {
                                            *accent
                                        } else {
                                            th.text_muted
                                        };
                                        for i in 0..n {
                                            let y = bar_zone.top() + (i as f32 + 0.5) * step_y;
                                            let frac = 0.58 + 0.36 * (((i * 7 + n) % 5) as f32 / 4.0);
                                            let w = bar_zone.width() * frac;
                                            cp.rect_filled(
                                                Rect::from_min_size(
                                                    Pos2::new(bar_zone.left(), y - bar_h * 0.5),
                                                    Vec2::new(w, bar_h),
                                                ),
                                                1.0,
                                                bar_col,
                                            );
                                        }

                                        cp.text(
                                            Pos2::new(card_r.center().x, card_r.top() + 114.0),
                                            egui::Align2::CENTER_CENTER,
                                            format!("{}", count),
                                            egui::FontId::monospace(30.0),
                                            if selected { *accent } else { th.text_primary },
                                        );
                                        cp.text(
                                            Pos2::new(card_r.center().x, card_r.top() + 148.0),
                                            egui::Align2::CENTER_CENTER,
                                            "TRACKS",
                                            egui::FontId::monospace(10.0),
                                            if selected { th.text_primary } else { th.text_muted },
                                        );
                                    });
                                }
                            });

                            ui.add_space(20.0);
                            ui.horizontal(|ui| {
                                for (mode, lbl, col) in [
                                    (UiThemeMode::Dark, "DARK", TE_AMBER),
                                    (UiThemeMode::Field, "FIELD", TE_CYAN),
                                    (UiThemeMode::Light, "LIGHT", TE_ORANGE),
                                    (UiThemeMode::Wii, "WII", Color32::from_rgb(52, 190, 237)),
                                ] {
                                    let on = self.theme_mode == mode;
                                    if Self::te_button(ui, lbl, on, col).clicked() {
                                        self.theme_mode = mode;
                                        self.save_user_settings();
                                    }
                                    ui.add_space(3.0);
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if Self::te_button(ui, "START", true, TE_ORANGE).clicked() {
                                        launch_tracks = Some(self.launcher_track_choice);
                                    }
                                });
                            });
                        }

                        LauncherTab::Load => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("PROJECTS")
                                        .monospace()
                                        .size(11.5)
                                        .color(th.text_primary),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if Self::te_button(ui, "REFRESH", false, TE_CYAN).clicked() {
                                        self.scan_fihh_projects();
                                    }
                                });
                            });
                            ui.add_space(10.0);

                            if self.available_fihh_files.is_empty() {
                                ui.add_space(56.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        egui::RichText::new("NO .FIHH PROJECTS")
                                            .monospace()
                                            .size(10.5)
                                            .color(th.text_muted),
                                    );
                                });
                            } else {
                                let mut open_file: Option<String> = None;
                                egui::ScrollArea::vertical().max_height(215.0).show(ui, |ui| {
                                    let files = self.available_fihh_files.clone();
                                    for fname in files {
                                        let row_r = egui::Frame::new()
                                            .fill(th.surface_alt)
                                            .stroke(Stroke::new(1.0, th.panel_border))
                                            .corner_radius(6.0)
                                            .inner_margin(egui::Margin::symmetric(10, 6))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(
                                                        egui::RichText::new(&fname)
                                                            .monospace()
                                                            .size(11.0)
                                                            .color(th.text_primary),
                                                    );
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(egui::Align::Center),
                                                        |ui| {
                                                            if Self::te_button(ui, "OPEN", true, TE_CYAN).clicked() {
                                                                open_file = Some(fname.clone());
                                                            }
                                                        },
                                                    );
                                                });
                                            })
                                            .response;
                                        let click_r = row_r.interact(Sense::click());
                                        if click_r.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if click_r.clicked() {
                                            open_file = Some(fname.clone());
                                        }
                                        ui.add_space(5.0);
                                    }
                                });
                                if let Some(fname) = open_file {
                                    self.project_filename =
                                        fname.trim_end_matches(".fihh").to_string();
                                    self.overwrite_confirmed = false;
                                    let _ = self.cmd_tx.push(TransportCmd::LoadProject {
                                        path: fname,
                                    });
                                    self.rack_selected_track = 0;
                                    self.selected_audio_clip_id = None;
                                    self.selected_drum_clip_index = None;
                                    self.selected_midi_clip_id = None;
                                    self.clear_multi_clip_selection();
                                    self.session_started = true;
                                    self.show_launcher = false;
                                    self.switch_tab(ScreenTab::Tracks);
                                }
                            }
                        }

                        LauncherTab::Settings => {
                            egui::ScrollArea::vertical()
                                .id_salt("launcher_settings_scroll")
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new("AUDIO")
                                            .monospace()
                                            .size(11.5)
                                            .color(th.text_primary),
                                    );
                                    ui.add_space(8.0);

                                    ui.label(
                                        egui::RichText::new("INPUT")
                                            .monospace()
                                            .size(10.0)
                                            .color(TE_AMBER),
                                    );
                                    egui::ComboBox::from_id_salt("launcher_in_combo")
                                        .selected_text(&self.selected_input)
                                        .width(420.0)
                                        .show_ui(ui, |ui| {
                                            for p in &self.available_inputs {
                                                ui.selectable_value(&mut self.selected_input, p.clone(), p);
                                            }
                                        });

                                    ui.add_space(8.0);
                                    ui.label(
                                        egui::RichText::new(if cfg!(target_os = "windows") {
                                            "OUTPUT (STEREO)"
                                        } else {
                                            "OUTPUT L"
                                        })
                                            .monospace()
                                            .size(10.0)
                                            .color(TE_CYAN),
                                    );
                                    egui::ComboBox::from_id_salt("launcher_out_l_combo")
                                        .selected_text(&self.selected_out_l)
                                        .width(420.0)
                                        .show_ui(ui, |ui| {
                                            for p in &self.available_outputs {
                                                ui.selectable_value(&mut self.selected_out_l, p.clone(), p);
                                            }
                                        });

                                    #[cfg(not(target_os = "windows"))]
                                    {
                                        ui.add_space(8.0);
                                        ui.label(
                                            egui::RichText::new("OUTPUT R")
                                                .monospace()
                                                .size(10.0)
                                                .color(TE_CYAN),
                                        );
                                        egui::ComboBox::from_id_salt("launcher_out_r_combo")
                                            .selected_text(&self.selected_out_r)
                                            .width(420.0)
                                            .show_ui(ui, |ui| {
                                                for p in &self.available_outputs {
                                                    ui.selectable_value(&mut self.selected_out_r, p.clone(), p);
                                                }
                                            });
                                    }

                                    ui.add_space(10.0);
                                    self.render_buffer_size_selector(ui);

                                    ui.add_space(14.0);
                                    ui.horizontal(|ui| {
                                        if Self::te_button(ui, "REFRESH", false, TE_CYAN).clicked() {
                                            self.refresh_audio_ports();
                                        }
                                        if Self::te_button(ui, "APPLY", true, TE_MINT).clicked() {
                                            self.apply_audio_routing();
                                        }
                                    });
                                });
                        }
                    }
                });
            });

        if let Some(track_count) = launch_tracks {
            let _ = self.cmd_tx.push(TransportCmd::NewProject { track_count });
            self.project_filename = "untitled".to_string();
            self.overwrite_confirmed = false;
            self.rack_selected_track = 0;
            self.selected_audio_clip_id = None;
            self.selected_drum_clip_index = None;
            self.session_started = true;
            self.show_launcher = false;
            self.switch_tab(ScreenTab::Tracks);
        }
    }
}

impl eframe::App for FihhlabApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        while let Ok(cmd) = self.bg_cmd_rx.try_recv() {
            let _ = self.cmd_tx.push(cmd);
        }
        while let Ok(msg) = self.bg_banner_rx.try_recv() {
            self.set_banner(&msg);
        }

        // Sync live telemetry to phone Remote Companion only when a client is actively connected
        if self.remote_server.is_running() {
            if self.remote_server.has_recent_client() {
                self.remote_server
                    .update_telemetry(&self.telemetry, self.theme_mode.to_u8());
            }
            for rcmd in self.remote_server.poll_commands() {
                if let TransportCmd::SetTrackFx(t, fx) = rcmd {
                    if t < MAX_TRACKS {
                        self.telemetry.track_fx[t] = fx;
                        self.fx_sync_hold_frames = 3;
                    }
                }
                let _ = self.cmd_tx.push(rcmd);
            }
        }

        if self.fx_sync_hold_frames > 0 {
            self.fx_sync_hold_frames -= 1;
        }
        while let Ok(t) = self.ui_rx.pop() {
            if let Some(msg) = &t.status_banner {
                if msg.starts_with("EXPORTED")
                    || msg.starts_with("EXPORT ERROR")
                    || msg.starts_with("NO USED TRACKS")
                {
                    self.is_exporting = false;
                }
                self.set_banner(msg.clone());
            }
            if let Some(ref vsts) = t.pending_vst_restore {
                let mut restored = 0usize;
                for st in vsts.iter() {
                    if st.track < MAX_TRACKS && st.slot < crate::vst_host::MAX_VST_SLOTS {
                        let p = std::path::PathBuf::from(&st.path);
                        if p.exists() {
                            let fmt = match st.format {
                                0 => crate::vst_host::VstFormat::Vst3,
                                1 => crate::vst_host::VstFormat::Vst2,
                                2 => crate::vst_host::VstFormat::Clap,
                                _ => crate::vst_host::VstFormat::Ladspa,
                            };
                            let name = p
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("PLUGIN")
                                .to_string();
                            let info = crate::vst_host::VstPluginInfo {
                                name,
                                vendor: String::new(),
                                format: fmt,
                                path: p,
                            };
                            if let Ok(mut loaded) = crate::vst_host::load_vst_plugin(
                                &info,
                                self.sample_rate,
                                self.buffer_size.max(512),
                            ) {
                                loaded.enabled = st.enabled;
                                for (pi, &pv) in st.params.iter().enumerate() {
                                    loaded.processor.set_param(pi, pv);
                                    if let Some(cp) = loaded.cached_params.get_mut(pi) {
                                        cp.value = pv;
                                    }
                                }
                                let ui_info = loaded.ui_info();
                                self.track_vst_ui[st.track][st.slot] = Some(ui_info);
                                let holder = std::sync::Arc::new(std::sync::Mutex::new(Some(loaded)));
                                let _ = self.cmd_tx.push(TransportCmd::LoadTrackVst {
                                    track: st.track,
                                    slot: st.slot,
                                    plugin: holder,
                                });
                                restored += 1;
                            }
                        }
                    }
                }
                if restored > 0 {
                    self.set_banner(format!("RESTORED {} PLUGIN(S)", restored));
                }
            }
            if self.fx_sync_hold_frames == 0 {
                self.track_fx_ui = t.track_fx;
                for i in 0..MAX_TRACKS {
                    self.selected_amp_preset[i] = t.track_amp_presets[i] as usize;
                    self.selected_vocal_preset[i] = t.track_vocal_presets[i] as usize;
                }
            }
            self.master_drive_ui = t.master_drive;
            self.master_grain_ui = t.master_grain;
            self.master_gain_ui = t.master_gain;
            self.master_speed_ui = t.master_speed;
            self.drum_active_slot = t.drum_active_slot;
            self.drum_kit_mode = t.drum_kit_mode;
            self.drum_slot_presets = t.drum_slot_presets;
            self.drum_preset = t.drum_slot_presets[self.drum_active_slot % DRUM_BANKS];
            self.drum_slot_patterns = t.drum_patterns;
            self.drum_pattern = t.drum_patterns[self.drum_active_slot % DRUM_BANKS];
            self.bpm_ui = t.bpm;
            if self.rack_selected_track >= t.track_count {
                self.rack_selected_track = 0;
            }
            if let Some(new_id) = t.last_created_midi_clip_id {
                self.selected_midi_clip_id = Some(new_id);
            }
            if let Some(d_idx) = self.selected_drum_clip_index {
                if d_idx >= t.drum_clips.len() {
                    self.selected_drum_clip_index = None;
                }
            }
            if t.synth_sync_gen != self.synth_sync_gen_seen {
                self.synth_sync_gen_seen = t.synth_sync_gen;
                self.track_synth_engine = t.track_synth_engine;
                self.track_synth_preset = t.track_synth_preset;
                self.track_synth_params = t.track_synth_params;
                let cur_t = t.armed_track.unwrap_or(t.active_track).min(MAX_TRACKS - 1);
                self.synth_ui_track = cur_t;
                let eng = self.track_synth_engine[cur_t];
                self.synth_engine = eng;
                self.synth_preset_bank[eng as usize] = self.track_synth_preset[cur_t];
                self.synth_params_bank[eng as usize] = self.track_synth_params[cur_t];
                self.synth_baseline_bank[eng as usize] = self.track_synth_params[cur_t];
                self.load_synth_ui_from_bank(eng);
            }
            self.telemetry = t;
        }

        if let Some(started) = self.status_timer {
            if started.elapsed() >= Duration::from_millis(2500) {
                self.status_msg.clear();
                self.status_timer = None;
            }
        }

        if self.telemetry.quit_ready {
            self.allow_quit = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        if ui.ctx().input(|i| i.viewport().close_requested()) {
            if self.is_exporting {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.set_banner("WAIT FOR EXPORT TO FINISH");
            } else if self.telemetry.dirty && !self.allow_quit {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.overwrite_confirmed = false;
                self.show_close_confirm = true;
            } else {
                // Clean exit: remove crash recovery snapshot
                let _ = std::fs::remove_file(crate::types::recovery_file_path());
            }
        }

        let cur_midi_seq = self.midi_manager.activity_seq();
        if cur_midi_seq != self.midi_last_seen_seq {
            self.midi_last_seen_seq = cur_midi_seq;
            self.midi_led_until = Some(Instant::now() + Duration::from_millis(160));
        }
        let midi_led_on = self
            .midi_led_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);
        let midi_learning = self.midi_manager.learning_target().is_some();

        crate::vst_host::poll_native_editors();
        let vst_ui_open = crate::vst_host::has_open_native_editors();

        let active_anim = self.telemetry.is_playing
            || self.telemetry.is_recording
            || self.telemetry.tape_scrub_active
            || self.telemetry.tape_velocity.abs() > 0.01
            || self.telemetry.drum_audition
            || self.telemetry.midi_audition
            || self.telemetry.count_in_beat > 0
            || self.is_exporting
            || self.status_timer.is_some()
            || midi_led_on
            || midi_learning
            || vst_ui_open
            || self.orchid.is_animating()
            || self.telemetry.master_peak > 0.002
            || self.telemetry.input_peak > 0.002;
        ui.ctx().request_repaint_after(Duration::from_millis(if active_anim {
            16
        } else if self.current_tab == ScreenTab::Tuner {
            25
        } else if self.telemetry.monitor_enabled {
            45
        } else {
            160
        }));

        let typing_in_modal = self.is_any_modal_open();
        let text_input_focused = ui.ctx().egui_wants_keyboard_input();

        // Periodic crash-safe save: updates open file in-place OR writes hidden recovery snapshot for unsaved work
        if self.session_started
            && self.telemetry.dirty
            && !self.telemetry.is_playing
            && !self.telemetry.is_recording
            && self.last_autosave_time.elapsed() >= Duration::from_secs(25)
        {
            self.last_autosave_time = Instant::now();
            if self.telemetry.current_project_file.is_some() {
                let _ = self.cmd_tx.push(TransportCmd::AutoSaveProject);
            } else {
                let _ = self.cmd_tx.push(TransportCmd::SaveRecoverySnapshot);
            }
        }

        if !typing_in_modal && !text_input_focused {
            ui.ctx().input(|i| {
                if i.key_pressed(egui::Key::Enter) && !i.modifiers.ctrl && !i.modifiers.alt {
                    let _ = self.cmd_tx.push(TransportCmd::Rewind);
                    if self.tracks_follow_playhead {
                        self.tracks_view_start_sec = 0.0;
                    }
                }
                if i.key_pressed(egui::Key::Space) {
                    if self.telemetry.is_playing || self.telemetry.count_in_beat > 0 {
                        let _ = self.cmd_tx.push(TransportCmd::Stop);
                    } else {
                        let _ = self.cmd_tx.push(TransportCmd::Play);
                    }
                }
                let orchid_capturing = self.current_tab == ScreenTab::Synth
                    && self.orchid.enabled
                    && matches!(
                        self.synth_engine.ui_layout(),
                        crate::types::SynthUiLayout::RealPiano | crate::types::SynthUiLayout::ModularSynth
                    );
                if i.key_pressed(egui::Key::Tab) && !orchid_capturing {
                    let next = match self.current_tab {
                        ScreenTab::Tape => ScreenTab::Tracks,
                        ScreenTab::Tracks => ScreenTab::Rack,
                        ScreenTab::Rack => {
                            let has_inst = self.telemetry.track_roles[..self.telemetry.track_count.min(MAX_TRACKS)]
                                .iter()
                                .any(|&r| r == crate::presets::TrackRole::Instrument);
                            if has_inst { ScreenTab::Amp } else { ScreenTab::Synth }
                        }
                        ScreenTab::Amp => ScreenTab::Synth,
                        ScreenTab::Synth => ScreenTab::Drums,
                        ScreenTab::Drums => ScreenTab::Tuner,
                        ScreenTab::Tuner => ScreenTab::Tape,
                    };
                    self.switch_tab(next);
                }

                if i.modifiers.ctrl && i.key_pressed(egui::Key::Z) {
                    let _ = self.cmd_tx.push(TransportCmd::Undo);
                }

                let mut copy_clip = i.modifiers.ctrl && i.key_pressed(egui::Key::C);
                let mut paste_clip = i.modifiers.ctrl && i.key_pressed(egui::Key::V);
                for ev in &i.raw.events {
                    match ev {
                        egui::Event::Copy => copy_clip = true,
                        egui::Event::Paste(_) => paste_clip = true,
                        _ => {}
                    }
                }

                if copy_clip {
                    if let Some(sel_id) = self.selected_audio_clip_id {
                        if let Some(clip) = self.telemetry.audio_clips.iter().find(|c| c.id == sel_id) {
                            self.copied_audio_clip = Some(clip.clone());
                            self.set_banner("CLIP COPIED");
                        }
                    }
                }
                if paste_clip {
                    if let Some(clip) = self.copied_audio_clip.clone() {
                        let _ = self.cmd_tx.push(TransportCmd::PasteAudioClip {
                            clip,
                            target_track: self.telemetry.active_track,
                            target_start: self.telemetry.playhead,
                        });
                    }
                }
                if i.modifiers.ctrl && i.key_pressed(egui::Key::D) {
                    if let Some(sel_id) = self.selected_audio_clip_id {
                        let _ = self.cmd_tx.push(TransportCmd::DuplicateAudioClip { id: sel_id });
                    }
                }

                if self.current_tab == ScreenTab::Tracks
                    && !self.show_piano_roll
                    && i.key_pressed(egui::Key::Escape)
                    && self.multi_clip_count() > 0
                {
                    self.clear_multi_clip_selection();
                }

                if self.current_tab == ScreenTab::Tracks
                    && (i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
                {
                    if !self.show_piano_roll && self.multi_clip_count() > 0 {
                        let a_ids: Vec<usize> = self.multi_selected_audio_clips.drain(..).collect();
                        let m_ids: Vec<usize> = self.multi_selected_midi_clips.drain(..).collect();
                        let mut d_idxs: Vec<usize> = self.multi_selected_drum_clips.drain(..).collect();
                        d_idxs.sort_unstable();
                        d_idxs.reverse();
                        for aid in a_ids {
                            let _ = self.cmd_tx.push(TransportCmd::DeleteAudioClip(aid));
                        }
                        for mid in m_ids {
                            let _ = self.cmd_tx.push(TransportCmd::RemoveMidiClip { id: mid });
                        }
                        for didx in d_idxs {
                            if let Some(dc) = self.telemetry.drum_clips.get(didx) {
                                let _ = self.cmd_tx.push(TransportCmd::RemoveDrumClipAt {
                                    track: dc.track,
                                    bar: dc.start_bar,
                                });
                            }
                        }
                        self.selected_audio_clip_id = None;
                        self.selected_drum_clip_index = None;
                        self.selected_midi_clip_id = None;
                    } else if let Some(sel_id) = self.selected_audio_clip_id.take() {
                        let _ = self.cmd_tx.push(TransportCmd::DeleteAudioClip(sel_id));
                    } else if let Some(d_idx) = self.selected_drum_clip_index.take() {
                        if let Some(dc) = self.telemetry.drum_clips.get(d_idx) {
                            let _ = self.cmd_tx.push(TransportCmd::RemoveDrumClipAt {
                                track: dc.track,
                                bar: dc.start_bar,
                            });
                        }
                    } else if !self.show_piano_roll {
                        if let Some(m_id) = self.selected_midi_clip_id.take() {
                            let _ = self.cmd_tx.push(TransportCmd::RemoveMidiClip { id: m_id });
                        }
                    }
                }

                if !i.modifiers.ctrl && !orchid_capturing {
                    let jump_bars: isize = if i.modifiers.shift { 4 } else { 1 };
                    if i.key_pressed(egui::Key::Comma) {
                        let _ = self.cmd_tx.push(TransportCmd::StepBars(-jump_bars));
                    }
                    if i.key_pressed(egui::Key::Period) {
                        let _ = self.cmd_tx.push(TransportCmd::StepBars(jump_bars));
                    }

                    if i.key_pressed(egui::Key::R) {
                        let _ = self.cmd_tx.push(TransportCmd::RecordToggle);
                    }

                    let number_row_keys: [egui::Key; 12] = [
                        egui::Key::Num1,
                        egui::Key::Num2,
                        egui::Key::Num3,
                        egui::Key::Num4,
                        egui::Key::Num5,
                        egui::Key::Num6,
                        egui::Key::Num7,
                        egui::Key::Num8,
                        egui::Key::Num9,
                        egui::Key::Num0,
                        egui::Key::Minus,
                        egui::Key::Equals,
                    ];

                    for (idx, k) in number_row_keys.iter().enumerate() {
                        if idx < self.telemetry.track_count && i.key_pressed(*k) {
                            let _ = self.cmd_tx.push(TransportCmd::ToggleArm(idx));
                            self.rack_selected_track = idx;
                        }
                    }

                    if self.telemetry.track_count >= 11 && i.key_pressed(egui::Key::Quote) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleArm(10));
                        self.rack_selected_track = 10;
                    }
                    if self.telemetry.track_count >= 12 && i.key_pressed(egui::Key::Slash) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleArm(11));
                        self.rack_selected_track = 11;
                    }
                }

                if self.current_tab != ScreenTab::Synth && !i.modifiers.ctrl {
                    if i.key_pressed(egui::Key::A) {
                        self.automation_mode = !self.automation_mode;
                        self.dragging_auto_point = None;
                        if self.current_tab != ScreenTab::Tracks {
                            self.switch_tab(ScreenTab::Tracks);
                        }
                        self.set_banner(if self.automation_mode {
                            "AUTOMATION VIEW: ON"
                        } else {
                            "AUTOMATION VIEW: OFF"
                        });
                    }
                    if i.key_pressed(egui::Key::V) {
                        if let Some(sel_id) = self.selected_audio_clip_id {
                            let _ = self.cmd_tx.push(TransportCmd::ToggleAudioClipReverse(sel_id));
                        }
                    }
                    if i.key_pressed(egui::Key::S) {
                        if let Some(sel_id) = self.selected_audio_clip_id {
                            let _ = self.cmd_tx.push(TransportCmd::SplitAudioClip {
                                id: sel_id,
                                split_sample: self.telemetry.playhead,
                            });
                        }
                    }
                    if i.key_pressed(egui::Key::I) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleMonitor);
                    }
                    if i.key_pressed(egui::Key::K) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleMetronome);
                    }
                    if i.key_pressed(egui::Key::L) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleLoop);
                    }
                }
            });
        }

        if (ui.ctx().zoom_factor() - self.ui_scale).abs() > 0.01 {
            ui.ctx().set_zoom_factor(self.ui_scale);
        }

        let th = self.theme();
        let mut visuals = if self.theme_mode.is_dark() {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = th.chassis;
        visuals.widgets.inactive.expansion = 0.0;
        visuals.widgets.hovered.expansion = 0.0;
        visuals.widgets.active.expansion = 0.0;
        visuals.widgets.open.expansion = 0.0;
        ui.ctx().set_visuals(visuals);

        if self.show_close_confirm {
            let mut close_req = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "close_confirm_modal",
                "UNSAVED CHANGES",
                TE_CORAL,
                390.0,
                Some(&mut close_req),
                |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Unsaved changes. Folder: {}",
                            projects_dir().display()
                        ))
                            .monospace()
                            .size(10.5)
                            .color(th.text_primary),
                    );
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("PROJECT NAME (.fihh)").monospace().size(9.5).color(TE_AMBER));
                    ui.add_space(3.0);
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.project_filename)
                                .desired_width(ui.available_width())
                                .font(egui::FontId::monospace(12.0)),
                        )
                        .changed()
                    {
                        self.overwrite_confirmed = false;
                    }

                    let collision = self.check_name_collision(&self.project_filename);
                    if let Some(ref existing_f) = collision {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!("⚠ '{}' ALREADY EXISTS.", existing_f))
                                .monospace()
                                .size(10.0)
                                .color(TE_ORANGE),
                        );
                    }

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if collision.is_some() && !self.overwrite_confirmed {
                            if Self::te_button(ui, "OVERWRITE & QUIT", true, TE_CORAL).clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::SaveProject {
                                    path: self.project_filename.clone(),
                                    overwrite: true,
                                    quit_after: true,
                                });
                                self.show_close_confirm = false;
                            }
                        } else if Self::te_button(ui, "SAVE & QUIT", true, TE_MINT).clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::SaveProject {
                                path: self.project_filename.clone(),
                                overwrite: false,
                                quit_after: true,
                            });
                            self.show_close_confirm = false;
                        }
                        if Self::te_button(ui, "DISCARD & QUIT", true, TE_ORANGE).clicked() {
                            self.allow_quit = true;
                            self.show_close_confirm = false;
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_close_confirm = false;
                        }
                    });
                },
            );
            if close_req {
                self.show_close_confirm = false;
            }
        }

        if self.show_save_modal {
            let mut close_req = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "save_project_modal",
                "SAVE PROJECT",
                TE_MINT,
                370.0,
                Some(&mut close_req),
                |ui| {
                    ui.label(egui::RichText::new(format!("FOLDER: {}", projects_dir().display())).monospace().size(9.5).color(th.text_muted));
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("PROJECT NAME").monospace().size(10.0).color(TE_MINT));
                    ui.add_space(3.0);
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.project_filename)
                                .desired_width(ui.available_width())
                                .font(egui::FontId::monospace(12.0)),
                        )
                        .changed()
                    {
                        self.overwrite_confirmed = false;
                    }

                    let collision = self.check_name_collision(&self.project_filename);
                    if let Some(ref existing_f) = collision {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "⚠ '{}' ALREADY EXISTS. RENAME OR OVERWRITE:",
                                existing_f
                            ))
                            .monospace()
                            .size(9.5)
                            .color(TE_ORANGE),
                        );
                    }

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if collision.is_some() {
                            if Self::te_button(ui, "REPLACE EXISTING", true, TE_CORAL).clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::SaveProject {
                                    path: self.project_filename.clone(),
                                    overwrite: true,
                                    quit_after: false,
                                });
                                self.show_save_modal = false;
                            }
                        } else if Self::te_button(ui, "SAVE .FIHH", true, TE_MINT).clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::SaveProject {
                                path: self.project_filename.clone(),
                                overwrite: false,
                                quit_after: false,
                            });
                            self.show_save_modal = false;
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_save_modal = false;
                        }
                    });
                },
            );
            if close_req {
                self.show_save_modal = false;
            }
        }

        if self.show_load_modal {
            let mut close_req = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "open_project_modal",
                "OPEN PROJECT",
                TE_CYAN,
                380.0,
                Some(&mut close_req),
                |ui| {
                    ui.label(egui::RichText::new(format!("FOLDER: {}", projects_dir().display())).monospace().size(9.5).color(th.text_muted));
                    ui.add_space(8.0);
                    if !self.available_fihh_files.is_empty() {
                        ui.label(egui::RichText::new("SAVED PROJECTS:").monospace().size(9.5).color(TE_CYAN));
                        ui.add_space(3.0);
                        egui::ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                            for f in &self.available_fihh_files {
                                let base = f.trim_end_matches(".fihh");
                                if ui.selectable_label(self.project_filename == base, f).clicked() {
                                    self.project_filename = base.to_string();
                                }
                            }
                        });
                        ui.add_space(8.0);
                    }
                    ui.label(egui::RichText::new("FILE NAME").monospace().size(10.0).color(th.text_muted));
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.project_filename)
                            .desired_width(ui.available_width())
                            .font(egui::FontId::monospace(12.0)),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "LOAD .FIHH", true, TE_CYAN).clicked() {
                            if !self.project_filename.trim().is_empty() {
                                let _ = self.cmd_tx.push(TransportCmd::LoadProject {
                                    path: self.project_filename.clone(),
                                });
                                self.rack_selected_track = 0;
                                self.selected_audio_clip_id = None;
                                self.selected_drum_clip_index = None;
                                self.selected_midi_clip_id = None;
                                self.clear_multi_clip_selection();
                                self.session_started = true;
                                self.show_load_modal = false;
                            }
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_load_modal = false;
                        }
                    });
                },
            );
            if close_req {
                self.show_load_modal = false;
            }
        }

        if self.show_import_modal {
            let mut close_req = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "import_audio_modal",
                "IMPORT AUDIO (WAV / MP3)",
                TE_ORANGE,
                420.0,
                Some(&mut close_req),
                |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "TARGET: TRK {:02} AT PLAYHEAD",
                            self.telemetry.active_track + 1
                        ))
                        .monospace()
                        .size(10.0)
                        .color(TE_ORANGE),
                    );
                    ui.add_space(8.0);
                    if !self.available_import_files.is_empty() {
                        ui.label(egui::RichText::new("DETECTED AUDIO FILES:").monospace().size(9.5).color(TE_CYAN));
                        ui.add_space(3.0);
                        egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                            let list = self.available_import_files.clone();
                            for (name, full_path) in list {
                                if ui.selectable_label(self.import_path == full_path, &name).clicked() {
                                    self.import_path = full_path;
                                }
                            }
                        });
                        ui.add_space(8.0);
                    }
                    ui.label(egui::RichText::new("AUDIO FILE (WAV / MP3 / FLAC / OGG / M4A / AAC / AIFF / CAF)").monospace().size(10.0).color(th.text_muted));
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.import_path)
                            .desired_width(ui.available_width())
                            .font(egui::FontId::monospace(11.0)),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "IMPORT TO TRACK", true, TE_MINT).clicked() {
                            if !self.import_path.trim().is_empty() {
                                let _ = self.cmd_tx.push(TransportCmd::ImportAudioFile {
                                    path: self.import_path.clone(),
                                    target_track: self.telemetry.active_track,
                                    target_start: self.telemetry.playhead,
                                });
                                self.show_import_modal = false;
                            }
                        }
                        if Self::te_button(ui, "REFRESH", false, TE_CYAN).clicked() {
                            self.scan_importable_audio();
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_import_modal = false;
                        }
                    });
                },
            );
            if close_req {
                self.show_import_modal = false;
            }
        }

        if self.show_export_modal {
            let mut close_req = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "export_audio_modal",
                "EXPORT AUDIO",
                TE_MINT,
                400.0,
                Some(&mut close_req),
                |ui| {
                    ui.label(egui::RichText::new(format!("OUTPUT: {}", projects_dir().display())).monospace().size(9.5).color(th.text_muted));
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("FILE NAME").monospace().size(10.0).color(TE_MINT));
                    ui.add_space(3.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.export_filename)
                            .desired_width(ui.available_width())
                            .font(egui::FontId::monospace(12.0)),
                    );

                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("FORMAT").monospace().size(10.0).color(th.text_muted));
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(
                            ui,
                            "WAV (24-BIT)",
                            self.export_format == ExportFormat::Wav,
                            TE_CYAN,
                        )
                        .clicked()
                        {
                            self.export_format = ExportFormat::Wav;
                        }
                        if Self::te_button(
                            ui,
                            "MP3 (320K)",
                            self.export_format == ExportFormat::Mp3,
                            TE_ORANGE,
                        )
                        .clicked()
                        {
                            self.export_format = ExportFormat::Mp3;
                        }
                    });

                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("MODE").monospace().size(10.0).color(th.text_muted));
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(
                            ui,
                            "FULL MIX",
                            !self.export_options.stems_mode,
                            TE_MINT,
                        )
                        .clicked()
                        {
                            self.export_options.stems_mode = false;
                        }
                        if Self::te_button(
                            ui,
                            "STEMS (ACTIVE TRACKS)",
                            self.export_options.stems_mode,
                            TE_AMBER,
                        )
                        .clicked()
                        {
                            self.export_options.stems_mode = true;
                        }
                    });

                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("PROCESSING").monospace().size(10.0).color(th.text_muted));
                    ui.add_space(3.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(
                            ui,
                            if self.export_options.include_fx { "FX: ON" } else { "FX: OFF" },
                            self.export_options.include_fx,
                            TE_CYAN,
                        )
                        .clicked()
                        {
                            self.export_options.include_fx = !self.export_options.include_fx;
                        }
                        if Self::te_button(
                            ui,
                            if self.export_options.include_eq { "EQ: ON" } else { "EQ: OFF" },
                            self.export_options.include_eq,
                            TE_MINT,
                        )
                        .clicked()
                        {
                            self.export_options.include_eq = !self.export_options.include_eq;
                        }
                        if Self::te_button(
                            ui,
                            if self.export_options.include_auto { "AUTO: ON" } else { "AUTO: OFF" },
                            self.export_options.include_auto,
                            TE_VIOLET,
                        )
                        .clicked()
                        {
                            self.export_options.include_auto = !self.export_options.include_auto;
                        }
                    });

                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "EXPORT NOW", true, TE_MINT).clicked() {
                            self.export_progress.store(0, std::sync::atomic::Ordering::Relaxed);
                            self.export_stage.store(0, std::sync::atomic::Ordering::Relaxed);
                            if self
                                .cmd_tx
                                .push(TransportCmd::ExportAudio {
                                    filename: self.export_filename.clone(),
                                    format: self.export_format,
                                    options: self.export_options,
                                })
                                .is_ok()
                            {
                                self.is_exporting = true;
                                self.show_export_modal = false;
                            } else {
                                self.set_banner("ENGINE BUSY, TRY AGAIN");
                            }
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_export_modal = false;
                        }
                    });
                },
            );
            if close_req {
                self.show_export_modal = false;
            }
        }

        if let Some((pend_t, pend_role)) = self.pending_role_change {
            let safe_t = pend_t.min(MAX_TRACKS - 1);
            let cur_role = self.telemetry.track_roles[safe_t];
            let mut close_req = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "role_change_confirm_modal",
                "CHANGE TRACK MODE",
                TE_AMBER,
                380.0,
                Some(&mut close_req),
                |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "Switch TRK {:02} from {} to {}?",
                            safe_t + 1,
                            cur_role.label(),
                            pend_role.label()
                        ))
                        .monospace()
                        .size(12.5)
                        .color(th.text_primary),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Reset track effects?")
                            .monospace()
                            .size(10.0)
                            .color(TE_AMBER),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "CONFIRM", true, TE_CORAL).clicked() {
                            self.apply_track_role_change(safe_t, pend_role);
                            self.pending_role_change = None;
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.pending_role_change = None;
                        }
                    });
                },
            );
            if close_req {
                self.pending_role_change = None;
            }
        }

        if self.is_exporting {
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "exporting_audio_modal",
                "EXPORTING AUDIO",
                TE_MINT,
                330.0,
                None,
                |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(6.0);
                        ui.add(egui::Spinner::new().size(28.0).color(TE_MINT));
                        ui.add_space(10.0);
                        let stage_val = self.export_stage.load(std::sync::atomic::Ordering::Relaxed);
                        let stage_txt = match stage_val {
                            0 => "RENDERING FULL TRACK...".to_string(),
                            100 => "ENCODING MP3...".to_string(),
                            t => format!("RENDERING STEM TRK {:02}...", t),
                        };
                        ui.label(
                            egui::RichText::new(stage_txt)
                                .monospace()
                                .size(11.5)
                                .color(th.text_primary),
                        );
                        ui.add_space(8.0);
                        let pct_raw = self.export_progress.load(std::sync::atomic::Ordering::Relaxed);
                        let frac = (pct_raw as f32 / 1000.0).clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(260.0)
                                .fill(TE_MINT)
                                .show_percentage(),
                        );
                        ui.add_space(6.0);
                        let ext = match self.export_format {
                            ExportFormat::Wav => "WAV",
                            ExportFormat::Mp3 => "MP3",
                        };
                        ui.label(
                            egui::RichText::new(format!("{} ({})", self.export_filename, ext))
                                .monospace()
                                .size(10.0)
                                .color(TE_CYAN),
                        );
                        ui.add_space(4.0);
                    });
                },
            );
        }

        if self.show_audio_settings {
            let mut close_req = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "audio_settings_modal",
                "SETTINGS",
                TE_CYAN,
                740.0,
                Some(&mut close_req),
                |ui| {
                    // Clean full-width top tab bar (fixed 740px modal, zero jumping across tabs)
                    ui.horizontal(|ui| {
                        for (tab, lbl, acc) in [
                            (SettingsTab::Audio, "AUDIO", TE_CYAN),
                            (SettingsTab::Midi, "MIDI", TE_MINT),
                            (SettingsTab::Design, "DESIGN", TE_AMBER),
                            (SettingsTab::Remote, "REMOTE", TE_ORANGE),
                            (SettingsTab::Keys, "KEYS", TE_VIOLET),
                            (SettingsTab::About, "ABOUT", TE_CORAL),
                        ] {
                            if Self::te_button(ui, lbl, self.settings_tab == tab, acc).clicked() {
                                self.settings_tab = tab;
                            }
                            ui.add_space(2.0);
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(10.0);

                    let content_w = ui.available_width().max(680.0);
                    ui.vertical(|ui| {
                        ui.set_min_height(370.0);
                        match self.settings_tab {
                        SettingsTab::Audio => {
                            let col_w = ((content_w - 14.0) * 0.5).max(280.0);
                            let combo_w = (col_w - 28.0).max(220.0);
                            ui.columns(2, |cols| {
                                // LEFT CARD: Audio I/O Routing
                                egui::Frame::new()
                                    .fill(th.surface_alt)
                                    .stroke(Stroke::new(1.0, th.panel_border))
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(12, 10))
                                    .show(&mut cols[0], |ui| {
                                        ui.set_width(col_w - 24.0);
                                        ui.set_min_height(340.0);
                                        ui.label(egui::RichText::new("AUDIO I/O").monospace().size(10.0).color(TE_CYAN));
                                        ui.add_space(4.0);
                                        ui.separator();
                                        ui.add_space(8.0);

                                        ui.label(egui::RichText::new("INPUT").monospace().size(9.0).color(th.text_muted));
                                        ui.add_space(3.0);
                                        egui::ComboBox::from_id_salt("in_combo")
                                            .selected_text(&self.selected_input)
                                            .width(combo_w)
                                            .show_ui(ui, |ui| {
                                                for p in &self.available_inputs {
                                                    ui.selectable_value(&mut self.selected_input, p.clone(), p);
                                                }
                                            });

                                        ui.add_space(10.0);
                                        ui.label(
                                            egui::RichText::new(if cfg!(target_os = "windows") {
                                                "OUTPUT (STEREO)"
                                            } else {
                                                "OUTPUT L"
                                            })
                                                .monospace()
                                                .size(9.0)
                                                .color(th.text_muted),
                                        );
                                        ui.add_space(3.0);
                                        egui::ComboBox::from_id_salt("out_l_combo")
                                            .selected_text(&self.selected_out_l)
                                            .width(combo_w)
                                            .show_ui(ui, |ui| {
                                                for p in &self.available_outputs {
                                                    ui.selectable_value(&mut self.selected_out_l, p.clone(), p);
                                                }
                                            });

                                        #[cfg(not(target_os = "windows"))]
                                        {
                                            ui.add_space(10.0);
                                            ui.label(egui::RichText::new("OUTPUT R").monospace().size(9.0).color(th.text_muted));
                                            ui.add_space(3.0);
                                            egui::ComboBox::from_id_salt("out_r_combo")
                                                .selected_text(&self.selected_out_r)
                                                .width(combo_w)
                                                .show_ui(ui, |ui| {
                                                    for p in &self.available_outputs {
                                                        ui.selectable_value(&mut self.selected_out_r, p.clone(), p);
                                                    }
                                                });
                                        }

                                        ui.add_space(16.0);
                                        ui.horizontal(|ui| {
                                            if Self::te_button(ui, "REFRESH", false, TE_CYAN).clicked() {
                                                self.refresh_audio_ports();
                                            }
                                            if Self::te_button(ui, "APPLY", true, TE_MINT).clicked() {
                                                self.apply_audio_routing();
                                            }
                                        });
                                    });

                                // RIGHT COLUMN: Driver/Buffer card + Metronome/Input card
                                cols[1].vertical(|ui| {
                                    egui::Frame::new()
                                        .fill(th.surface_alt)
                                        .stroke(Stroke::new(1.0, th.panel_border))
                                        .corner_radius(6.0)
                                        .inner_margin(egui::Margin::symmetric(12, 10))
                                        .show(ui, |ui| {
                                            self.render_buffer_size_selector(ui);
                                        });

                                    ui.add_space(10.0);

                                    egui::Frame::new()
                                        .fill(th.surface_alt)
                                        .stroke(Stroke::new(1.0, th.panel_border))
                                        .corner_radius(6.0)
                                        .inner_margin(egui::Margin::symmetric(12, 10))
                                        .show(ui, |ui| {
                                            ui.label(egui::RichText::new("METRONOME & INPUT").monospace().size(10.0).color(TE_AMBER));
                                            ui.add_space(4.0);
                                            ui.separator();
                                            ui.add_space(8.0);

                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("VOL").monospace().size(9.0).color(th.text_muted));
                                                let mut mvol_pct = (self.metro_volume * 100.0).round();
                                                if ui
                                                    .add(egui::Slider::new(&mut mvol_pct, 0.0..=150.0).suffix("%"))
                                                    .changed()
                                                {
                                                    self.metro_volume = (mvol_pct / 100.0).clamp(0.0, 1.5);
                                                    let _ = self.cmd_tx.push(TransportCmd::SetMetroVolume(self.metro_volume));
                                                    self.save_user_settings();
                                                }
                                            });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("CLICK").monospace().size(9.0).color(th.text_muted));
                                                for (idx, lbl) in [(0u8, "WOOD"), (1u8, "TICK"), (2u8, "BEEP")] {
                                                    if Self::te_button(ui, lbl, self.metro_sound == idx, TE_AMBER).clicked() {
                                                        self.metro_sound = idx;
                                                        let _ = self.cmd_tx.push(TransportCmd::SetMetroSound(idx));
                                                        self.save_user_settings();
                                                    }
                                                }
                                            });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("COUNT-IN").monospace().size(9.0).color(th.text_muted));
                                                for (bars, lbl) in [(1u8, "1 BAR"), (2u8, "2 BARS")] {
                                                    if Self::te_button(ui, lbl, self.count_in_bars == bars, TE_CYAN).clicked() {
                                                        self.count_in_bars = bars;
                                                        let _ = self.cmd_tx.push(TransportCmd::SetCountInBars(bars));
                                                        self.save_user_settings();
                                                    }
                                                }
                                            });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("IN GAIN").monospace().size(9.0).color(th.text_muted));
                                                let mut in_db = (20.0 * self.input_gain_ui.max(0.25).log10()).clamp(-12.0, 12.0);
                                                if ui
                                                    .add(egui::Slider::new(&mut in_db, -12.0..=12.0).suffix(" dB"))
                                                    .changed()
                                                {
                                                    self.input_gain_ui = 10.0f32.powf(in_db / 20.0).clamp(0.25, 4.0);
                                                    let _ = self.cmd_tx.push(TransportCmd::SetInputGain(self.input_gain_ui));
                                                    self.save_user_settings();
                                                }
                                                if (self.input_gain_ui - 1.0).abs() > 0.02
                                                    && Self::te_button(ui, "0", false, th.text_muted).clicked()
                                                {
                                                    self.input_gain_ui = 1.0;
                                                    let _ = self.cmd_tx.push(TransportCmd::SetInputGain(1.0));
                                                    self.save_user_settings();
                                                }
                                            });
                                        });
                                });
                            });
                        }
                        SettingsTab::Midi => {
                            let cfg = self.midi_manager.config_snapshot();
                            let learning = self.midi_manager.learning_target();
                            let last_msg = self.midi_manager.last_message();

                            // Top card: Device selector + Ableton-style TRACK / REMOTE + Routing + Channel + Octave
                            egui::Frame::new()
                                .fill(th.surface_alt)
                                .stroke(Stroke::new(1.0, th.panel_border))
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (led_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                                        let led_col = if midi_led_on {
                                            TE_MINT
                                        } else if self.midi_manager.connected_port.is_some() {
                                            Color32::from_rgb(44, 92, 66)
                                        } else {
                                            th.text_muted
                                        };
                                        ui.painter().circle_filled(led_rect.center(), 4.5, led_col);
                                        ui.label(
                                            egui::RichText::new("MIDI IN")
                                                .monospace()
                                                .size(10.0)
                                                .color(TE_MINT),
                                        );
                                        ui.add_space(4.0);
                                        let cur_label = self
                                            .midi_manager
                                            .connected_port
                                            .clone()
                                            .unwrap_or_else(|| "NONE".to_string());
                                        let ports = self.midi_manager.available_ports.clone();
                                        let mut pick: Option<String> = None;
                                        egui::ComboBox::from_id_salt("midi_port_combo")
                                            .selected_text(cur_label)
                                            .width(240.0)
                                            .show_ui(ui, |ui| {
                                                if ports.is_empty() {
                                                    ui.label(
                                                        egui::RichText::new("NO MIDI DEVICES FOUND")
                                                            .monospace()
                                                            .size(9.5)
                                                            .color(th.text_muted),
                                                    );
                                                } else {
                                                    for p in &ports {
                                                        let selected = self
                                                            .midi_manager
                                                            .connected_port
                                                            .as_deref()
                                                            == Some(p.as_str());
                                                        if ui.selectable_label(selected, p).clicked() {
                                                            pick = Some(p.clone());
                                                        }
                                                    }
                                                }
                                            });
                                        if let Some(p) = pick {
                                            if let Err(e) = self.midi_manager.connect_port(&p) {
                                                self.set_banner(e);
                                            }
                                        }

                                        if Self::te_button(ui, "REFRESH", false, TE_CYAN).clicked() {
                                            self.midi_manager.refresh_ports();
                                        }
                                        if self.midi_manager.connected_port.is_some()
                                            && Self::te_button(ui, "OFF", false, TE_CORAL).clicked()
                                        {
                                            self.midi_manager.disconnect();
                                            self.midi_manager.update_config(|c| c.selected_port.clear());
                                        }

                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(&last_msg)
                                                    .monospace()
                                                    .size(9.5)
                                                    .color(if midi_led_on { TE_MINT } else { th.text_muted }),
                                            );
                                        });
                                    });

                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        if Self::te_button(ui, "TRACK", cfg.track_enabled, TE_MINT).clicked() {
                                            self.midi_manager.update_config(|c| c.track_enabled = !c.track_enabled);
                                        }
                                        if Self::te_button(ui, "REMOTE", cfg.remote_enabled, TE_AMBER).clicked() {
                                            self.midi_manager.update_config(|c| c.remote_enabled = !c.remote_enabled);
                                        }
                                        ui.separator();
                                        for r in [
                                            crate::midi_io::MidiRouting::Auto,
                                            crate::midi_io::MidiRouting::Synth,
                                            crate::midi_io::MidiRouting::Drums,
                                        ] {
                                            if Self::te_button(ui, r.label(), cfg.routing == r, TE_CYAN).clicked() {
                                                self.midi_manager.update_config(|c| c.routing = r);
                                            }
                                        }
                                        ui.separator();
                                        ui.label(
                                            egui::RichText::new("CH")
                                                .monospace()
                                                .size(9.5)
                                                .color(th.text_muted),
                                        );
                                        let ch_lbl = if cfg.channel_filter == 0 {
                                            "ALL".to_string()
                                        } else {
                                            format!("{:02}", cfg.channel_filter)
                                        };
                                        let mut new_ch = cfg.channel_filter;
                                        egui::ComboBox::from_id_salt("midi_ch_combo")
                                            .selected_text(ch_lbl)
                                            .width(56.0)
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut new_ch, 0, "ALL");
                                                for ch in 1..=16u8 {
                                                    ui.selectable_value(&mut new_ch, ch, format!("CH {:02}", ch));
                                                }
                                            });
                                        if new_ch != cfg.channel_filter {
                                            self.midi_manager.update_config(|c| c.channel_filter = new_ch);
                                        }

                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if Self::te_button(ui, "+12", false, th.text_muted).clicked() {
                                                self.midi_manager.update_config(|c| c.transpose = (c.transpose + 12).clamp(-24, 24));
                                            }
                                            if Self::te_button(ui, "0", cfg.transpose == 0, TE_CYAN).clicked() {
                                                self.midi_manager.update_config(|c| c.transpose = 0);
                                            }
                                            if Self::te_button(ui, "-12", false, th.text_muted).clicked() {
                                                self.midi_manager.update_config(|c| c.transpose = (c.transpose - 12).clamp(-24, 24));
                                            }
                                            ui.label(
                                                egui::RichText::new(format!("OCT {:+}", cfg.transpose))
                                                    .monospace()
                                                    .size(9.5)
                                                    .color(TE_AMBER),
                                            );
                                        });
                                    });
                                });

                            if let Some(tgt) = learning {
                                ui.add_space(6.0);
                                egui::Frame::new()
                                    .fill(Color32::from_rgba_unmultiplied(255, 92, 36, 28))
                                    .stroke(Stroke::new(1.0, TE_ORANGE))
                                    .corner_radius(5.0)
                                    .inner_margin(egui::Margin::symmetric(10, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!("MIDI LEARN · MOVE KNOB OR HIT PAD FOR {}", tgt.label()))
                                                    .monospace()
                                                    .size(9.5)
                                                    .color(TE_ORANGE),
                                            );
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if Self::te_button(ui, "CANCEL", false, TE_CORAL).clicked() {
                                                    self.midi_manager.cancel_learn();
                                                }
                                            });
                                        });
                                    });
                            }

                            ui.add_space(10.0);

                            // Side-by-side 2-column layout: Left = Drum Pads, Right = Controls CC Learn
                            ui.columns(2, |cols| {
                                // LEFT COLUMN: DRUM PADS (all 6 visible, zero clipping!)
                                egui::Frame::new()
                                    .fill(th.surface_alt)
                                    .stroke(Stroke::new(1.0, th.panel_border))
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(10, 8))
                                    .show(&mut cols[0], |ui| {
                                        ui.set_min_height(280.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("DRUM PADS · NOTE LEARN")
                                                    .monospace()
                                                    .size(9.5)
                                                    .color(TE_CORAL),
                                            );
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if Self::te_button(ui, "RESET", false, th.text_muted).clicked() {
                                                    self.midi_manager.update_config(|c| {
                                                        c.drum_pad_notes = crate::midi_io::DEFAULT_DRUM_PAD_NOTES;
                                                    });
                                                }
                                            });
                                        });
                                        ui.add_space(6.0);
                                        ui.separator();
                                        ui.add_space(6.0);
                                        for pad_i in 0..crate::drums::DRUM_VOICES {
                                            let tgt = crate::midi_io::MidiBindTarget::DrumPad(pad_i);
                                            let is_l = learning == Some(tgt);
                                            let note = cfg.drum_pad_notes[pad_i];
                                            egui::Frame::new()
                                                .fill(th.surface)
                                                .stroke(Stroke::new(
                                                    1.0,
                                                    if is_l { TE_ORANGE } else { th.panel_border },
                                                ))
                                                .corner_radius(5.0)
                                                .inner_margin(egui::Margin::symmetric(8, 6))
                                                .show(ui, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            egui::RichText::new(format!("{:02}", pad_i + 1))
                                                                .monospace()
                                                                .size(9.0)
                                                                .color(th.text_muted),
                                                        );
                                                        ui.label(
                                                            egui::RichText::new(crate::midi_io::DRUM_PAD_NAMES[pad_i])
                                                                .monospace()
                                                                .size(10.0)
                                                                .color(th.text_primary),
                                                        );
                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            if Self::te_button(
                                                                ui,
                                                                if is_l { "WAIT..." } else { "LEARN" },
                                                                is_l,
                                                                TE_ORANGE,
                                                            )
                                                            .clicked()
                                                            {
                                                                if is_l {
                                                                    self.midi_manager.cancel_learn();
                                                                } else {
                                                                    self.midi_manager.start_learn(tgt);
                                                                }
                                                            }
                                                            ui.add_space(6.0);
                                                            ui.label(
                                                                egui::RichText::new(format!(
                                                                    "{} · {:03}",
                                                                    crate::midi_io::midi_note_name(note),
                                                                    note
                                                                ))
                                                                .monospace()
                                                                .size(9.0)
                                                                .color(TE_CYAN),
                                                            );
                                                        });
                                                    });
                                                });
                                            ui.add_space(5.0);
                                        }
                                    });

                                // RIGHT COLUMN: CONTROLS CC LEARN (spacious scrollable table)
                                egui::Frame::new()
                                    .fill(th.surface_alt)
                                    .stroke(Stroke::new(1.0, th.panel_border))
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(10, 8))
                                    .show(&mut cols[1], |ui| {
                                        ui.set_min_height(280.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new("CONTROLS · CC LEARN")
                                                    .monospace()
                                                    .size(9.5)
                                                    .color(TE_AMBER),
                                            );
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if Self::te_button(ui, "RESET", false, th.text_muted).clicked() {
                                                    self.midi_manager.update_config(|c| {
                                                        c.cc_mappings = crate::midi_io::MidiConfig::default().cc_mappings;
                                                    });
                                                }
                                            });
                                        });
                                        ui.add_space(6.0);
                                        ui.separator();
                                        ui.add_space(6.0);
                                        egui::ScrollArea::vertical()
                                            .id_salt("midi_cc_scroll")
                                            .auto_shrink([false, false])
                                            .min_scrolled_height(240.0)
                                            .max_height(260.0)
                                            .show(ui, |ui| {
                                                for &tgt in &crate::midi_io::MidiBindTarget::CC_TARGETS {
                                                    let is_l = learning == Some(tgt);
                                                    let mapped_cc = cfg.cc_for(tgt);
                                                    egui::Frame::new()
                                                        .fill(th.surface)
                                                        .stroke(Stroke::new(
                                                            1.0,
                                                            if is_l { TE_ORANGE } else { th.panel_border },
                                                        ))
                                                        .corner_radius(4.0)
                                                        .inner_margin(egui::Margin::symmetric(8, 4))
                                                        .show(ui, |ui| {
                                                            ui.horizontal(|ui| {
                                                                ui.label(
                                                                    egui::RichText::new(tgt.label())
                                                                        .monospace()
                                                                        .size(9.0)
                                                                        .color(th.text_primary),
                                                                );
                                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                    if mapped_cc.is_some()
                                                                        && Self::te_button(ui, "X", false, TE_CORAL).clicked()
                                                                    {
                                                                        self.midi_manager.update_config(|c| c.unbind_cc(tgt));
                                                                    }
                                                                    if Self::te_button(
                                                                        ui,
                                                                        if is_l { "WAIT..." } else { "LEARN" },
                                                                        is_l,
                                                                        TE_ORANGE,
                                                                    )
                                                                    .clicked()
                                                                    {
                                                                        if is_l {
                                                                            self.midi_manager.cancel_learn();
                                                                        } else {
                                                                            self.midi_manager.start_learn(tgt);
                                                                        }
                                                                    }
                                                                    ui.add_space(4.0);
                                                                    let cc_txt = mapped_cc
                                                                        .map(|c| format!("CC {:03}", c))
                                                                        .unwrap_or_else(|| "--".to_string());
                                                                    ui.label(
                                                                        egui::RichText::new(cc_txt)
                                                                            .monospace()
                                                                            .size(8.5)
                                                                            .color(if mapped_cc.is_some() { TE_MINT } else { th.text_muted }),
                                                                    );
                                                                });
                                                            });
                                                        });
                                                    ui.add_space(4.0);
                                                }
                                            });
                                    });
                            });
                        }
                        SettingsTab::Keys => {
                            let sections = [
                                (
                                    "TRANSPORT & GLOBAL",
                                    TE_AMBER,
                                    vec![
                                        ("SPACE", "Play / Stop"),
                                        ("ENTER", "Rewind to bar 1"),
                                        ("R", "Record toggle"),
                                        ("L", "Loop toggle"),
                                        ("K", "Metronome"),
                                        ("I", "Input monitor"),
                                        (", / .", "Step 1 bar"),
                                        ("SHIFT + , / .", "Jump 4 bars"),
                                        ("TAB", "Next tab"),
                                        ("1 - 0 / - / =", "Arm track 1 - 12"),
                                        ("A", "Automation view"),
                                        ("CTRL + Z", "Undo"),
                                    ],
                                ),
                                (
                                    "TRACKS & CLIPS",
                                    TE_CYAN,
                                    vec![
                                        ("DRAG CLIP", "Move clip"),
                                        ("TOP-RIGHT EDGE", "Loop / repeat"),
                                        ("BOTTOM EDGE", "Trim / extend"),
                                        ("ALT + DRAG", "Multi-select clips"),
                                        ("ALT / CTRL + CLICK", "Toggle clip select"),
                                        ("S / V", "Split / Reverse audio"),
                                        ("CTRL + C / V / D", "Copy / Paste / Dup"),
                                        ("DEL / BACKSPACE", "Delete selected"),
                                        ("ESC", "Clear selection"),
                                        ("DOUBLE-CLICK TRK", "Rename / new MIDI"),
                                        ("RIGHT-CLICK LANE", "Add MIDI / Drum"),
                                        ("CTRL + CLICK S / R", "Multi-Solo / Arm"),
                                    ],
                                ),
                                (
                                    "PIANO ROLL",
                                    TE_VIOLET,
                                    vec![
                                        ("CLICK / DRAG", "Draw / erase note"),
                                        ("CTRL + CLICK", "Place Orchid chord"),
                                        ("SHIFT + CLICK", "Place Orchid arp"),
                                        ("O (ROLL)", "Toggle Chords panel"),
                                        ("Q W E T / Z X C B", "Roll chord / ext"),
                                        ("Y / U / D (ROLL)", "Voicing / clear ext"),
                                        ("SHIFT + ← / →", "Cycle arp mode"),
                                        ("SHIFT + ↑ / ↓", "Cycle arp rate"),
                                        ("ALT + DRAG", "Multi-select notes"),
                                        ("CTRL + A / ESC", "Select all / clear"),
                                        ("DEL / BACKSPACE", "Delete notes"),
                                        ("CTRL + WHEEL", "Horizontal zoom"),
                                        ("WHEEL", "Scroll octave"),
                                    ],
                                ),
                                (
                                    "SYNTH, TAPE & RACK",
                                    TE_MINT,
                                    vec![
                                        ("A - ; / W E T Y U O P", "Play synth keys"),
                                        ("Z / X", "Octave down / up"),
                                        ("SHIFT", "Sustain pedal"),
                                        ("1-4 / Q-R (ORCHID)", "Chord type / ext"),
                                        ("C../ / F G J K L", "13-key Orchid piano"),
                                        ("SHIFT / 5-6 (ORCHID)", "Cycle mode / voicing"),
                                        ("A / S / D (ORCHID)", "Dir/Pat / Div / Clear"),
                                        ("T / TAB (ORCHID)", "Bass / Hold latch"),
                                        ("DRAG REELS", "Tape scrub / rev"),
                                        ("DOUBLE-CLICK KNOB", "Reset knob"),
                                        ("ESC", "Close modal"),
                                    ],
                                ),
                            ];

                            let col_w = ((content_w - 22.0) * 0.5).max(280.0);
                            egui::ScrollArea::vertical()
                                .id_salt("settings_keys_scroll")
                                .max_height(370.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for pair in sections.chunks(2) {
                                        ui.columns(2, |cols| {
                                            for (ci, (title, color, rows)) in pair.iter().enumerate() {
                                                egui::Frame::new()
                                                    .fill(th.surface_alt)
                                                    .stroke(Stroke::new(1.0, th.panel_border))
                                                    .corner_radius(6.0)
                                                    .inner_margin(egui::Margin::symmetric(10, 8))
                                                    .show(&mut cols[ci], |ui| {
                                                        ui.set_width((col_w - 22.0).max(240.0));
                                                        ui.label(
                                                            egui::RichText::new(*title)
                                                                .monospace()
                                                                .size(9.5)
                                                                .color(*color),
                                                        );
                                                        ui.add_space(3.0);
                                                        ui.separator();
                                                        ui.add_space(4.0);
                                                        for (k, desc) in rows {
                                                            ui.horizontal(|ui| {
                                                                ui.label(
                                                                    egui::RichText::new(*k)
                                                                        .monospace()
                                                                        .size(8.5)
                                                                        .color(*color),
                                                                );
                                                                ui.with_layout(
                                                                    egui::Layout::right_to_left(egui::Align::Center),
                                                                    |ui| {
                                                                        ui.label(
                                                                            egui::RichText::new(*desc)
                                                                                .monospace()
                                                                                .size(8.5)
                                                                                .color(th.text_primary),
                                                                        );
                                                                    },
                                                                );
                                                            });
                                                            ui.add_space(1.5);
                                                        }
                                                    });
                                            }
                                        });
                                        ui.add_space(6.0);
                                    }
                                });
                        }
                        SettingsTab::Design => {
                            // Section 1: Theme
                            egui::Frame::new()
                                .fill(th.surface_alt)
                                .stroke(Stroke::new(1.0, th.panel_border))
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new("APPEARANCE · THEME")
                                            .monospace()
                                            .size(10.0)
                                            .color(TE_AMBER),
                                    );
                                    ui.add_space(4.0);
                                    ui.separator();
                                    ui.add_space(10.0);
                                    let theme_cards = [
                                        (
                                            UiThemeMode::Dark,
                                            "DARK",
                                            Color32::from_rgb(16, 18, 24),
                                            Color32::from_rgb(28, 31, 40),
                                            Color32::from_rgb(236, 240, 246),
                                            TE_AMBER,
                                        ),
                                        (
                                            UiThemeMode::Light,
                                            "LIGHT",
                                            Color32::from_rgb(236, 239, 245),
                                            Color32::from_rgb(212, 217, 226),
                                            Color32::from_rgb(24, 27, 34),
                                            TE_ORANGE,
                                        ),
                                        (
                                            UiThemeMode::Field,
                                            "FIELD",
                                            Color32::from_rgb(66, 70, 78),
                                            Color32::from_rgb(44, 48, 56),
                                            Color32::from_rgb(242, 245, 249),
                                            TE_CYAN,
                                        ),
                                        (
                                            UiThemeMode::Wii,
                                            "WII",
                                            Color32::from_rgb(245, 247, 250),
                                            Color32::from_rgb(226, 232, 240),
                                            Color32::from_rgb(48, 56, 66),
                                            Color32::from_rgb(36, 186, 238),
                                        ),
                                    ];
                                    ui.columns(4, |cols| {
                                        for (idx, (mode, label, bg, bar_bg, txt_col, accent)) in
                                            theme_cards.iter().enumerate()
                                        {
                                            let sel = self.theme_mode == *mode;
                                            cols[idx].vertical_centered(|ui| {
                                                let (r, resp) = ui.allocate_exact_size(
                                                    Vec2::new(ui.available_width(), 96.0),
                                                    Sense::click(),
                                                );
                                                if resp.clicked() {
                                                    self.theme_mode = *mode;
                                                    self.save_user_settings();
                                                }
                                                let cp = ui.painter_at(r);
                                                cp.rect_filled(r, 8.0, *bg);
                                                cp.rect_stroke(
                                                    r,
                                                    8.0,
                                                    Stroke::new(
                                                        if sel { 2.0 } else { 1.0 },
                                                        if sel { *accent } else { Color32::from_gray(96) },
                                                    ),
                                                    egui::StrokeKind::Inside,
                                                );
                                                cp.rect_filled(
                                                    Rect::from_min_size(
                                                        Pos2::new(r.left() + 10.0, r.top() + 12.0),
                                                        Vec2::new(r.width() - 20.0, 18.0),
                                                    ),
                                                    4.0,
                                                    *bar_bg,
                                                );
                                                cp.circle_filled(
                                                    Pos2::new(r.right() - 18.0, r.top() + 21.0),
                                                    3.5,
                                                    *accent,
                                                );
                                                cp.text(
                                                    Pos2::new(r.center().x, r.bottom() - 22.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    *label,
                                                    egui::FontId::monospace(11.0),
                                                    *txt_col,
                                                );
                                            });
                                        }
                                    });
                                });

                            ui.add_space(10.0);

                            // Section 2: Display Scale (persisted automatically)
                            egui::Frame::new()
                                .fill(th.surface_alt)
                                .stroke(Stroke::new(1.0, th.panel_border))
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::symmetric(12, 10))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new("DISPLAY · UI SCALE")
                                                .monospace()
                                                .size(10.0)
                                                .color(TE_CYAN),
                                        );
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(format!("{}%", (self.ui_scale * 100.0).round() as i32))
                                                    .monospace()
                                                    .size(10.0)
                                                    .color(TE_MINT),
                                            );
                                        });
                                    });
                                    ui.add_space(4.0);
                                    ui.separator();
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        for (sc, lbl) in [
                                            (0.85f32, "85%"),
                                            (0.90, "90%"),
                                            (1.00, "100%"),
                                            (1.10, "110%"),
                                            (1.20, "120%"),
                                        ] {
                                            let active = (self.ui_scale - sc).abs() < 0.015;
                                            if Self::te_button(ui, lbl, active, TE_CYAN).clicked() {
                                                self.ui_scale = sc;
                                                ui.ctx().set_zoom_factor(sc);
                                                self.save_user_settings();
                                            }
                                        }
                                        ui.add_space(10.0);
                                        let mut pct = (self.ui_scale * 100.0).round();
                                        if ui
                                            .add(egui::Slider::new(&mut pct, 85.0..=125.0).suffix("%"))
                                            .changed()
                                        {
                                            self.ui_scale = (pct / 100.0).clamp(0.85, 1.25);
                                            ui.ctx().set_zoom_factor(self.ui_scale);
                                            self.save_user_settings();
                                        }
                                    });
                                });
                        }
                        SettingsTab::Remote => {
                            let running = self.remote_server.is_running();
                            let connected = self.remote_server.has_recent_client();
                            let (status_txt, status_col) = if connected {
                                ("CONNECTED", TE_MINT)
                            } else if running {
                                ("READY", TE_AMBER)
                            } else {
                                ("OFF", th.text_muted)
                            };
                            ui.columns(2, |cols| {
                                // Left Card: QR Code
                                egui::Frame::new()
                                    .fill(th.surface_alt)
                                    .stroke(Stroke::new(1.0, th.panel_border))
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(12, 10))
                                    .show(&mut cols[0], |ui| {
                                        ui.set_min_height(330.0);
                                        ui.label(egui::RichText::new("MOBILE QR").monospace().size(10.0).color(TE_ORANGE));
                                        ui.add_space(4.0);
                                        ui.separator();
                                        ui.add_space(14.0);
                                        ui.vertical_centered(|ui| {
                                            if running {
                                                let qr_n = self.remote_server.qr.size;
                                                let quiet = 4usize;
                                                let total_cells = qr_n + quiet * 2;
                                                let box_px = 220.0;
                                                let (qr_rect, _) =
                                                    ui.allocate_exact_size(Vec2::splat(box_px), Sense::hover());
                                                let qp = ui.painter_at(qr_rect);
                                                qp.rect_filled(qr_rect, 8.0, Color32::WHITE);
                                                let cell = box_px / total_cells as f32;
                                                for r in 0..qr_n {
                                                    for c in 0..qr_n {
                                                        if self.remote_server.qr.get(r, c) {
                                                            let x = qr_rect.left() + (c + quiet) as f32 * cell;
                                                            let y = qr_rect.top() + (r + quiet) as f32 * cell;
                                                            qp.rect_filled(
                                                                Rect::from_min_size(
                                                                    Pos2::new(x, y),
                                                                    Vec2::splat(cell + 0.35),
                                                                ),
                                                                0.0,
                                                                Color32::BLACK,
                                                            );
                                                        }
                                                    }
                                                }
                                            } else {
                                                ui.add_space(80.0);
                                                ui.label(
                                                    egui::RichText::new("REMOTE SERVER OFF")
                                                        .monospace()
                                                        .size(10.0)
                                                        .color(th.text_muted),
                                                );
                                            }
                                        });
                                    });

                                // Right Card: Controls & URL
                                egui::Frame::new()
                                    .fill(th.surface_alt)
                                    .stroke(Stroke::new(1.0, th.panel_border))
                                    .corner_radius(6.0)
                                    .inner_margin(egui::Margin::symmetric(12, 10))
                                    .show(&mut cols[1], |ui| {
                                        ui.set_min_height(330.0);
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new("REMOTE SESSION").monospace().size(10.0).color(TE_CYAN));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.label(
                                                    egui::RichText::new(status_txt)
                                                        .monospace()
                                                        .size(9.5)
                                                        .color(status_col),
                                                );
                                            });
                                        });
                                        ui.add_space(4.0);
                                        ui.separator();
                                        ui.add_space(12.0);

                                        if running {
                                            ui.label(egui::RichText::new("LOCAL URL").monospace().size(9.0).color(th.text_muted));
                                            ui.add_space(4.0);
                                            egui::Frame::new()
                                                .fill(th.surface)
                                                .stroke(Stroke::new(1.0, th.panel_border))
                                                .corner_radius(5.0)
                                                .inner_margin(egui::Margin::symmetric(10, 6))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(&self.remote_server.url)
                                                            .monospace()
                                                            .size(10.5)
                                                            .color(TE_CYAN),
                                                    );
                                                });
                                            ui.add_space(14.0);
                                        }

                                        if let Some(ref err) = self.remote_server.last_error {
                                            ui.label(
                                                egui::RichText::new(err)
                                                    .monospace()
                                                    .size(9.5)
                                                    .color(TE_CORAL),
                                            );
                                            ui.add_space(8.0);
                                        }

                                        ui.horizontal_wrapped(|ui| {
                                            if running {
                                                if Self::te_button(ui, "NEW QR", false, TE_AMBER).clicked() {
                                                    self.remote_server.rotate_token();
                                                    self.set_banner("QR UPDATED");
                                                }
                                                if Self::te_button(ui, "COPY URL", false, TE_CYAN).clicked() {
                                                    ui.ctx().copy_text(self.remote_server.url.clone());
                                                    self.set_banner("COPIED");
                                                }
                                                if Self::te_button(ui, "STOP", true, TE_CORAL).clicked() {
                                                    self.remote_server.stop();
                                                }
                                            } else if Self::te_button(ui, "START SERVER", true, TE_MINT).clicked() {
                                                self.remote_server.start();
                                            }
                                        });
                                    });
                            });
                        }
                        SettingsTab::About => {
                            let tex = self.fish_icon_tex.get_or_insert_with(|| {
                                let icon = crate::build_fish_icon();
                                let img = egui::ColorImage::from_rgba_unmultiplied(
                                    [icon.width as usize, icon.height as usize],
                                    &icon.rgba,
                                );
                                ui.ctx().load_texture(
                                    "fihhlab_about_icon",
                                    img,
                                    egui::TextureOptions::NEAREST,
                                )
                            });
                            let tex_id = tex.id();
                            ui.vertical_centered(|ui| {
                                ui.add_space(4.0);
                                ui.image((tex_id, Vec2::splat(64.0)));
                                ui.add_space(10.0);
                                ui.label(
                                    egui::RichText::new("fihhlab")
                                        .monospace()
                                        .size(18.0)
                                        .color(th.text_primary),
                                );
                                ui.label(
                                    egui::RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION")))
                                        .monospace()
                                        .size(11.0)
                                        .color(TE_ORANGE),
                                );
                                ui.add_space(12.0);
                                egui::Frame::new()
                                    .fill(th.surface_alt)
                                    .stroke(Stroke::new(1.0, th.panel_border))
                                    .corner_radius(8.0)
                                    .inner_margin(egui::Margin::same(12))
                                    .show(ui, |ui| {
                                        for (k, v) in [
                                            ("ENGINE", "fihhlab"),
                                            ("SAMPLE RATE", &format!("{} Hz", self.sample_rate as u32)),
                                            ("BUFFER", &format!("{} samples", self.audio_router.current_buffer_size())),
                                            ("PLATFORM", &format!("{} ({})", std::env::consts::OS, std::env::consts::ARCH)),
                                        ] {
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new(k).monospace().size(9.5).color(th.text_muted));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(egui::RichText::new(v).monospace().size(9.5).color(th.text_primary));
                                                });
                                            });
                                        }
                                    });
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    match self.updater.state() {
                                        crate::updater::UpdateState::Idle => {
                                            if Self::te_button(ui, "CHECK UPDATES", false, TE_CYAN).clicked() {
                                                self.updater.check_async(false);
                                            }
                                        }
                                        crate::updater::UpdateState::Checking => {
                                            ui.label(egui::RichText::new("CHECKING...").monospace().size(9.5).color(TE_CYAN));
                                        }
                                        crate::updater::UpdateState::UpToDate => {
                                            if Self::te_button(ui, "CHECK UPDATES", false, TE_CYAN).clicked() {
                                                self.updater.check_async(false);
                                            }
                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new("LATEST").monospace().size(9.5).color(TE_MINT));
                                        }
                                        crate::updater::UpdateState::Available(info) => {
                                            if Self::te_button(ui, &format!("UPDATE {}", info.tag), true, TE_MINT).clicked() {
                                                self.updater.install_and_restart_async(info);
                                            }
                                        }
                                        crate::updater::UpdateState::Downloading => {
                                            ui.label(egui::RichText::new("UPDATING...").monospace().size(9.5).color(TE_AMBER));
                                        }
                                        crate::updater::UpdateState::Error(err) => {
                                            if Self::te_button(ui, "RETRY", false, TE_CYAN).clicked() {
                                                self.updater.check_async(false);
                                            }
                                            ui.add_space(8.0);
                                            ui.label(egui::RichText::new(err).monospace().size(9.0).color(TE_CORAL));
                                        }
                                    }
                                });
                            });
                        }
                    }
                    });
                },
            );
            if close_req || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                if self.audio_router.is_asio_paused() {
                    self.audio_router.resume_asio();
                }
                self.show_audio_settings = false;
            }
        }

        // Startup update prompt modal (notifies the user before continuing when a new release is out)
        if !self.update_prompt_dismissed {
            match self.updater.state() {
                crate::updater::UpdateState::Available(info) => {
                    let mut close_upd = false;
                    let mut later_clicked = false;
                    Self::show_styled_modal(
                        ui.ctx(),
                        self.theme_mode,
                        "update_available_modal",
                        "UPDATE AVAILABLE",
                        TE_MINT,
                        360.0,
                        Some(&mut close_upd),
                        |ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "fihhlab {} is available (current: v{}).",
                                    info.tag,
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .monospace()
                                .size(10.0)
                                .color(th.text_primary),
                            );
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                if Self::te_button(ui, "UPDATE NOW", true, TE_MINT).clicked() {
                                    self.updater.install_and_restart_async(info.clone());
                                }
                                ui.add_space(6.0);
                                if Self::te_button(ui, "LATER", false, Color32::GRAY).clicked() {
                                    later_clicked = true;
                                }
                            });
                        },
                    );
                    if close_upd || later_clicked || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                        self.update_prompt_dismissed = true;
                    }
                }
                crate::updater::UpdateState::Downloading => {
                    Self::show_styled_modal(
                        ui.ctx(),
                        self.theme_mode,
                        "update_downloading_modal",
                        "UPDATING",
                        TE_AMBER,
                        320.0,
                        None,
                        |ui| {
                            ui.label(
                                egui::RichText::new("Downloading update, please wait...")
                                    .monospace()
                                    .size(10.0)
                                    .color(th.text_primary),
                            );
                        },
                    );
                }
                _ => {}
            }
        }

        egui::Panel::bottom("transport_bar")
            .frame(
                egui::Frame::new()
                    .fill(th.chassis)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if Self::te_transport_icon_button(ui, "REW", false, TE_CYAN)
                        .on_hover_text("Rewind to start (Enter)")
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::Rewind);
                    }
                    if Self::te_transport_icon_button(ui, "BACK", false, TE_CYAN)
                        .on_hover_text("Step back 1 bar")
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::StepBars(-1));
                    }
                    if Self::te_transport_icon_button(ui, "FWD", false, TE_CYAN)
                        .on_hover_text("Step forward 1 bar")
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::StepBars(1));
                    }

                    let play_active = self.telemetry.is_playing && !self.telemetry.is_recording;
                    if Self::te_transport_icon_button(ui, "PLAY", play_active, TE_MINT)
                        .on_hover_text("Play / Pause (Space)")
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::Play);
                    }
                    if Self::te_transport_icon_button(ui, "PAUSE", false, TE_AMBER)
                        .on_hover_text("Pause at playhead")
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::Stop);
                    }
                    if Self::te_transport_icon_button(ui, "STOP", false, TE_CYAN)
                        .on_hover_text("Stop & rewind")
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::Stop);
                        let _ = self.cmd_tx.push(TransportCmd::Rewind);
                    }

                    let rec_active = self.telemetry.is_recording || self.telemetry.count_in_beat > 0;
                    let rec_label = if self.telemetry.count_in_beat > 0 {
                        format!("● {}", self.telemetry.count_in_beat)
                    } else {
                        "● REC".to_string()
                    };
                    if Self::te_button(ui, &rec_label, rec_active, TE_CORAL)
                        .on_hover_text("Record / Stop Recording (R)")
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::RecordToggle);
                    }

                    // Compact Logic Pro X style Bar.Beat | Time LCD readout
                    let ph_sec = self.telemetry.playhead as f32 / self.sample_rate.max(1.0);
                    let beats_total = ph_sec * (self.telemetry.bpm.max(40.0) / 60.0);
                    let bar_num = (beats_total / 4.0).floor() as usize + 1;
                    let beat_num = (beats_total % 4.0).floor() as usize + 1;
                    let mins = (ph_sec / 60.0).floor() as usize;
                    let secs = (ph_sec % 60.0).floor() as usize;
                    egui::Frame::new()
                        .fill(Color32::from_rgb(10, 12, 16))
                        .stroke(Stroke::new(1.0, th.panel_border))
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("{:02}.{} | {:02}:{:02}", bar_num, beat_num, mins, secs))
                                    .monospace()
                                    .size(10.5)
                                    .color(TE_CYAN),
                            );
                        });

                    if self.current_tab != ScreenTab::Synth && self.current_tab != ScreenTab::Drums {
                        if Self::te_button(ui, "MON", self.telemetry.monitor_enabled, TE_AMBER)
                            .on_hover_text("Toggle live input monitoring (I)")
                            .clicked()
                        {
                            let _ = self.cmd_tx.push(TransportCmd::ToggleMonitor);
                        }
                    }

                    if Self::te_button(
                        ui,
                        if self.telemetry.overdub_mode { "OVERDUB" } else { "REPLACE" },
                        self.telemetry.overdub_mode,
                        TE_AMBER,
                    )
                    .on_hover_text("Toggle Overdub / Replace recording mode")
                    .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleOverdub);
                    }

                    ui.separator();

                    if Self::te_button(ui, "LOOP", self.telemetry.loop_enabled, TE_CYAN)
                        .on_hover_text("Toggle Cycle Loop (L)")
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleLoop);
                    }

                    ui.separator();
                    let tc = self.telemetry.track_count.clamp(1, MAX_TRACKS);
                    let cur_t = self.telemetry.armed_track.unwrap_or(self.telemetry.active_track).min(tc - 1);
                    let t_col = TRACK_COLORS[cur_t % MAX_TRACKS];
                    if Self::te_button(ui, "<", false, t_col)
                        .on_hover_text("Previous track")
                        .clicked()
                    {
                        let prev = if cur_t == 0 { tc - 1 } else { cur_t - 1 };
                        let _ = self.cmd_tx.push(TransportCmd::SelectTrack(prev));
                        self.rack_selected_track = prev;
                    }
                    if Self::te_button(
                        ui,
                        &format!("TRK {:02}/{}", cur_t + 1, tc),
                        self.telemetry.armed_track.is_some(),
                        TE_CORAL,
                    )
                    .on_hover_text("Click to Arm / Disarm track for recording")
                    .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleArm(cur_t));
                    }
                    if Self::te_button(ui, ">", false, t_col)
                        .on_hover_text("Next track")
                        .clicked()
                    {
                        let next = (cur_t + 1) % tc;
                        let _ = self.cmd_tx.push(TransportCmd::SelectTrack(next));
                        self.rack_selected_track = next;
                    }

                    if self.current_tab == ScreenTab::Tracks {
                        if let Some(sel_id) = self.selected_audio_clip_id {
                            if let Some(c) = self.telemetry.audio_clips.iter().find(|c| c.id == sel_id).cloned() {
                                ui.separator();
                                if Self::te_button(ui, "REV", c.reversed, TE_VIOLET).clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::ToggleAudioClipReverse(sel_id));
                                }
                                if Self::te_button(ui, "SPLIT", false, TE_AMBER).clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SplitAudioClip {
                                        id: sel_id,
                                        split_sample: self.telemetry.playhead,
                                    });
                                }
                                if Self::te_button(ui, "DUP", false, TE_CYAN).clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::DuplicateAudioClip { id: sel_id });
                                }
                            }
                        } else if let Some(d_idx) = self.selected_drum_clip_index {
                            if let Some(dc) = self.telemetry.drum_clips.get(d_idx).copied() {
                                ui.separator();
                                if Self::te_button(ui, "DEL DRUM", true, TE_CORAL).clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::RemoveDrumClipAt {
                                        track: dc.track,
                                        bar: dc.start_bar,
                                    });
                                    self.selected_drum_clip_index = None;
                                }
                            }
                        }
                    }
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            let avail_w = ui.available_width();
            let compact_mode = avail_w < 1180.0;
            ui.horizontal(|ui| {
                let title = if self.telemetry.dirty { "fihhlab*" } else { "fihhlab" };
                ui.label(
                    egui::RichText::new(title)
                        .monospace()
                        .size(15.0)
                        .color(th.text_primary),
                );

                ui.menu_button(
                    egui::RichText::new("FILE")
                        .monospace()
                        .size(10.5)
                        .color(th.text_primary),
                    |ui| {
                        if ui.button("Project Hub (NEW / LOAD / SETTINGS)...").clicked() {
                            self.scan_fihh_projects();
                            self.launcher_tab = LauncherTab::New;
                            self.show_launcher = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Save Project (.fihh)...").clicked() {
                            self.overwrite_confirmed = false;
                            self.show_save_modal = true;
                            ui.close();
                        }
                        if ui.button("Open Project (.fihh)...").clicked() {
                            self.scan_fihh_projects();
                            self.show_load_modal = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Import Audio (WAV / MP3)...").clicked() {
                            self.scan_importable_audio();
                            self.show_import_modal = true;
                            ui.close();
                        }
                        if ui.button("Export Audio (WAV / MP3)...").clicked() {
                            self.show_export_modal = true;
                            ui.close();
                        }
                    },
                );

                if !compact_mode {
                    let remote_conn = self.remote_server.has_recent_client();
                    if Self::te_button(
                        ui,
                        if remote_conn { "SETTINGS*" } else { "SETTINGS" },
                        self.show_audio_settings || remote_conn,
                        if remote_conn { TE_MINT } else { TE_CYAN },
                    )
                    .clicked()
                    {
                        self.buffer_size = self.audio_router.current_buffer_size();
                        self.show_audio_settings = !self.show_audio_settings;
                    }

                    if Self::te_button(ui, "NOTES", self.show_notes_modal, TE_AMBER).clicked() {
                        self.show_notes_modal = !self.show_notes_modal;
                    }
                    if Self::te_button(ui, "UNDO", false, TE_VIOLET).clicked() {
                        let _ = self.cmd_tx.push(TransportCmd::Undo);
                    }
                    if Self::te_button(ui, "CLR", false, TE_ORANGE).clicked() {
                        let _ = self.cmd_tx.push(TransportCmd::ClearTrack(self.telemetry.active_track));
                    }

                    ui.separator();

                    if Self::te_button(ui, "COUNT", self.telemetry.count_in_enabled, TE_AMBER).clicked() {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleCountIn);
                    }

                    if Self::te_button(ui, "MTR", self.telemetry.metro_enabled, TE_MINT).clicked() {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleMetronome);
                    }

                    if ui
                        .add(
                            egui::DragValue::new(&mut self.bpm_ui)
                                .range(40.0..=240.0)
                                .speed(0.5)
                                .suffix(" BPM"),
                        )
                        .changed()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::SetBpm(self.bpm_ui));
                    }

                    ui.separator();

                    let has_inst_tab = self.telemetry.track_roles
                        [..self.telemetry.track_count.min(MAX_TRACKS)]
                        .iter()
                        .any(|&r| r == crate::presets::TrackRole::Instrument)
                        || self.current_tab == ScreenTab::Amp;

                    for (tab, name, led, show) in [
                        (ScreenTab::Tape, "TAPE", TE_AMBER, true),
                        (ScreenTab::Tracks, "TRACKS", TE_CYAN, true),
                        (ScreenTab::Rack, "RACK", TE_MINT, true),
                        (ScreenTab::Amp, "AMP", TE_ORANGE, has_inst_tab),
                        (ScreenTab::Synth, "SYNTH", TE_ORANGE, true),
                        (ScreenTab::Drums, "DRUMS", TE_CORAL, true),
                        (ScreenTab::Tuner, "TUNER", TE_MINT, true),
                    ] {
                        if !show {
                            continue;
                        }
                        let active = self.current_tab == tab;
                        if Self::te_button(ui, name, active, led).clicked() {
                            self.switch_tab(tab);
                        }
                    }
                } else {
                    let active_tab_name = match self.current_tab {
                        ScreenTab::Tape => "TAPE",
                        ScreenTab::Tracks => "TRACKS",
                        ScreenTab::Rack => "RACK",
                        ScreenTab::Amp => "AMP",
                        ScreenTab::Synth => "SYNTH",
                        ScreenTab::Drums => "DRUMS",
                        ScreenTab::Tuner => "TUNER",
                    };
                    let has_inst_tab = self.telemetry.track_roles
                        [..self.telemetry.track_count.min(MAX_TRACKS)]
                        .iter()
                        .any(|&r| r == crate::presets::TrackRole::Instrument)
                        || self.current_tab == ScreenTab::Amp;
                    ui.menu_button(
                        egui::RichText::new(format!("≡ {}", active_tab_name))
                            .monospace()
                            .size(11.0)
                            .color(th.text_primary),
                        |ui| {
                            ui.label(egui::RichText::new("SECTIONS").monospace().size(9.5).color(TE_AMBER));
                            for (tab, name, show) in [
                                (ScreenTab::Tape, "TAPE", true),
                                (ScreenTab::Tracks, "TRACKS", true),
                                (ScreenTab::Rack, "RACK", true),
                                (ScreenTab::Amp, "AMP", has_inst_tab),
                                (ScreenTab::Synth, "SYNTH", true),
                                (ScreenTab::Drums, "DRUMS", true),
                                (ScreenTab::Tuner, "TUNER", true),
                            ] {
                                if !show {
                                    continue;
                                }
                                if ui.selectable_label(self.current_tab == tab, name).clicked() {
                                    self.switch_tab(tab);
                                    ui.close();
                                }
                            }
                            ui.separator();
                            if ui.button("SETTINGS...").clicked() {
                                self.buffer_size = self.audio_router.current_buffer_size();
                                self.show_audio_settings = !self.show_audio_settings;
                                ui.close();
                            }
                            if ui.button("UNDO").clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::Undo);
                                ui.close();
                            }
                            if ui.button("CLR TRACK").clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::ClearTrack(self.telemetry.active_track));
                                ui.close();
                            }
                            ui.separator();
                            if ui
                                .selectable_label(self.telemetry.count_in_enabled, "COUNT-IN")
                                .clicked()
                            {
                                let _ = self.cmd_tx.push(TransportCmd::ToggleCountIn);
                            }
                            if ui.selectable_label(self.telemetry.metro_enabled, "METRONOME (MTR)").clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::ToggleMetronome);
                            }
                            ui.horizontal(|ui| {
                                ui.label("BPM:");
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut self.bpm_ui)
                                            .range(40.0..=240.0)
                                            .speed(0.5),
                                    )
                                    .changed()
                                {
                                    let _ = self.cmd_tx.push(TransportCmd::SetBpm(self.bpm_ui));
                                }
                            });
                            if self.current_tab == ScreenTab::Tracks {
                                ui.separator();
                                if ui.selectable_label(self.automation_mode, "AUTOMATION (A)").clicked() {
                                    self.automation_mode = !self.automation_mode;
                                    self.dragging_auto_point = None;
                                }
                                ui.horizontal(|ui| {
                                    if ui.button("ZOOM -").clicked() {
                                        let next_v = (self.telemetry.view_seconds * 1.35).min(360.0);
                                        self.telemetry.view_seconds = next_v;
                                        let _ = self.cmd_tx.push(TransportCmd::SetViewSeconds(next_v));
                                    }
                                    if ui.button("ZOOM +").clicked() {
                                        let next_v = (self.telemetry.view_seconds / 1.35).max(4.0);
                                        self.telemetry.view_seconds = next_v;
                                        let _ = self.cmd_tx.push(TransportCmd::SetViewSeconds(next_v));
                                    }
                                });
                            }
                        },
                    );
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (m_rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 22.0), Sense::hover());
                    Self::draw_vertical_led_meter(
                        ui.painter(),
                        m_rect,
                        self.telemetry.master_peak.max(self.telemetry.input_peak * 0.85),
                        8,
                    );

                    if self.midi_manager.connected_port.is_some() {
                        let (led_r, led_resp) =
                            ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::click());
                        let col = if midi_led_on {
                            TE_MINT
                        } else {
                            Color32::from_rgb(46, 94, 68)
                        };
                        ui.painter().circle_filled(led_r.center(), 4.0, col);
                        if led_resp.on_hover_text("MIDI IN (CLICK FOR SETTINGS)").clicked() {
                            self.settings_tab = SettingsTab::Midi;
                            self.show_audio_settings = true;
                        }
                    }

                    if !self.status_msg.is_empty() && ui.available_width() > 120.0 {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&self.status_msg)
                                    .monospace()
                                    .size(10.0)
                                    .color(if self.theme_mode.is_dark() { TE_MINT } else { Color32::from_rgb(20, 120, 60) }),
                            )
                            .truncate(),
                        );
                    }
                });
            });

            ui.add_space(6.0);

            let screen_h = ui.available_height().max(180.0);

            // Authentic Nintendo Wii System Menu horizontal micro-stripe background
            if self.theme_mode == UiThemeMode::Wii {
                let bg_p = ui.ctx().layer_painter(egui::LayerId::background());
                let full_r = ui.ctx().content_rect();
                let stripe_col = Color32::from_rgba_unmultiplied(198, 212, 226, 90);
                let mut y = full_r.top();
                while y < full_r.bottom() {
                    bg_p.line_segment(
                        [Pos2::new(full_r.left(), y), Pos2::new(full_r.right(), y)],
                        Stroke::new(1.0, stripe_col),
                    );
                    y += 4.0;
                }
                // Soft Wii bottom silver-blue gloss band
                let footer_r = Rect::from_min_max(
                    Pos2::new(full_r.left(), (full_r.bottom() - 48.0).max(full_r.top())),
                    full_r.max,
                );
                bg_p.rect_filled(footer_r, 0.0, Color32::from_rgba_unmultiplied(214, 224, 236, 130));
                bg_p.line_segment(
                    [Pos2::new(full_r.left(), footer_r.top()), Pos2::new(full_r.right(), footer_r.top())],
                    Stroke::new(1.5, Color32::from_rgb(104, 204, 240)),
                );
            }

            match self.current_tab {
                ScreenTab::Tape => self.draw_op1_tape(ui, screen_h),
                ScreenTab::Tracks => self.draw_logic_tracks(ui, screen_h),
                ScreenTab::Rack => self.draw_fx_console(ui, screen_h),
                ScreenTab::Amp => self.draw_amp_console(ui, screen_h),
                ScreenTab::Synth => self.draw_synth_console(ui, screen_h),
                ScreenTab::Drums => self.draw_drums_console(ui, screen_h),
                ScreenTab::Tuner => self.draw_tuner_console(ui, screen_h),
            }

            // OS Drag & Drop audio files directly onto tracks
            let (hovered_files, dropped_files) = ui.ctx().input(|i| {
                (
                    i.raw.hovered_files.clone(),
                    i.raw.dropped_files.clone(),
                )
            });

            if !hovered_files.is_empty() {
                let fg = ui.ctx().layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("audio_drop_overlay"),
                ));
                let sr = ui.ctx().content_rect();
                fg.rect_filled(
                    sr,
                    0.0,
                    Color32::from_rgba_unmultiplied(10, 12, 16, 105),
                );
                fg.text(
                    sr.center(),
                    egui::Align2::CENTER_CENTER,
                    format!(
                        "DROP AUDIO TO IMPORT ONTO TRK {:02}",
                        self.telemetry.active_track + 1
                    ),
                    egui::FontId::monospace(14.0),
                    TE_CYAN,
                );
            }

            if !dropped_files.is_empty() {
                let base_track = self.telemetry.active_track;
                let base_start = self.telemetry.playhead;

                let mut imported_any = 0usize;
                for file in dropped_files {
                    let p = file.path();
                    let ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_lowercase();
                    if matches!(
                        ext.as_str(),
                        "wav" | "mp3" | "ogg" | "oga" | "flac" | "m4a" | "mp4" | "aac" | "alac" | "aiff" | "aif" | "aifc" | "caf" | "webm" | "mkv" | "mka" | "opus" | "wma"
                    ) {
                        let t = (base_track + imported_any)
                            .min(self.telemetry.track_count.saturating_sub(1));
                        let path_str = p.to_string_lossy().to_string();
                        let sr = self.sample_rate.round() as u32;
                        let tx = self.bg_cmd_tx.clone();
                        let btx = self.bg_banner_tx.clone();
                        std::thread::spawn(move || {
                            match crate::engine::FihhlabEngine::decode_audio_file_to_mono(&path_str, sr) {
                                Ok((samples, name, detected_bpm)) => {
                                    let _ = tx.send(TransportCmd::InsertDecodedAudio {
                                        track: t,
                                        start: base_start,
                                        samples: std::sync::Arc::new(samples),
                                        name,
                                        detected_bpm,
                                    });
                                }
                                Err(err) => {
                                    let _ = btx.send(err);
                                }
                            }
                        });
                        imported_any += 1;
                    }
                }
                if imported_any > 0 {
                    self.show_launcher = false;
                    self.set_banner("IMPORTING AUDIO...");
                    if self.current_tab != ScreenTab::Tracks {
                        self.switch_tab(ScreenTab::Tracks);
                    }
                } else {
                    self.set_banner("UNSUPPORTED FORMAT (WAV/MP3/FLAC/OGG/M4A/AAC/AIFF)");
                }
            }
        });

        if self.show_notes_modal {
            let mut close = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "notes_modal",
                "NOTES",
                TE_AMBER,
                640.0,
                Some(&mut close),
                |ui| {
                    self.draw_notes_console(ui, 420.0);
                },
            );
            if close || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                self.show_notes_modal = false;
            }
        }

        if let Some(rt) = self.renaming_track {
            let mut close = false;
            let mut confirm = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "rename_track_modal",
                &format!("RENAME TRACK {:02}", rt + 1),
                TRACK_COLORS[rt % MAX_TRACKS],
                340.0,
                Some(&mut close),
                |ui| {
                    ui.horizontal(|ui| {
                        let te = ui.add(
                            egui::TextEdit::singleline(&mut self.rename_track_buf)
                                .desired_width(210.0)
                                .font(egui::FontId::monospace(12.0)),
                        );
                        te.request_focus();
                        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            confirm = true;
                        }
                        if Self::te_button(ui, "OK", true, TE_MINT).clicked() {
                            confirm = true;
                        }
                    });
                },
            );
            if confirm {
                let name = self.rename_track_buf.clone();
                let _ = self.cmd_tx.push(TransportCmd::SetTrackName { track: rt, name });
                self.renaming_track = None;
            } else if close || ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                self.renaming_track = None;
            }
        }

        if self.show_launcher {
            self.draw_affinity_launcher_modal(ui.ctx());
        }
    }
}