#![allow(dead_code)]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod asio_win;
mod audio_io;
mod drums;
mod dsp;
mod engine;
mod midi_io;
mod presets;
mod remote;
mod synth;
mod types;
mod ui;
mod updater;
mod vst_host;

use crate::audio_io::platform::{init_audio_client, start_audio_engine, AudioRouter};
use crate::audio_io::SavedAudioSettings;
use crate::drums::{DrumKitMode, DrumPreset, LoFiAcousticDrums};
use crate::dsp::{MasterTapeDsp, TrackChannelDsp};
use crate::presets::TrackRole;
use crate::engine::FihhlabEngine;
use crate::synth::OmnichordSynth;
use crate::types::{
    default_track_names, ChordQuality, ExportFormat, ExportOptions, MasterAutoParam,
    MasterAutomation, SynthEngine, TrackAutoParam, TrackAutomation, TrackFxSettings, TransportCmd,
    UiTelemetry, MAX_SAMPLES, MAX_TRACKS, STRUM_STRINGS, SYNTH_ENGINE_COUNT, TOTAL_BUCKETS,
    WAVEFORM_BINS,
};
use crate::ui::{FihhlabApp, LauncherTab, ScreenTab, TunerPreset};
use eframe::egui;
use rtrb::RingBuffer;
use std::sync::Arc;

pub fn build_fish_icon() -> egui::IconData {
    let w: usize = 32;
    let h: usize = 32;
    let mut rgba = vec![0u8; w * h * 4];

    let put_px = |buf: &mut [u8], x: i32, y: i32, r: u8, g: u8, b: u8, a: u8| {
        if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
            let idx = ((y as usize) * w + (x as usize)) * 4;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = a;
        }
    };

    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            if dx * dx + dy * dy <= 15.0 * 15.0 {
                put_px(&mut rgba, x, y, 10, 12, 16, 255);
            }
        }
    }

    for x in 3..=10 {
        let half_h = ((11 - x) as f32 * 0.85).ceil() as i32;
        for dy in -half_h..=half_h {
            if x <= 5 && dy.abs() <= 1 {
                continue;
            }
            put_px(&mut rgba, x, 16 + dy, 235, 82, 28, 255);
        }
    }

    for i in 0..6 {
        let fx = 14 + i;
        let top_y = 10 - (i / 2);
        for fy in top_y..=11 {
            put_px(&mut rgba, fx, fy, 255, 132, 52, 255);
        }
    }

    for i in 0..4 {
        let fx = 15 + i;
        for fy in 21..=(22 + (i / 2)) {
            put_px(&mut rgba, fx, fy, 235, 82, 28, 255);
        }
    }

    for y in 9..=23 {
        for x in 10..=27 {
            let nx = (x as f32 - 18.5) / 8.8;
            let ny = (y as f32 - 16.0) / 5.4;
            if nx * nx + ny * ny <= 1.0 {
                if y <= 14 {
                    put_px(&mut rgba, x, y, 255, 112, 42, 255);
                } else if y <= 18 {
                    put_px(&mut rgba, x, y, 255, 138, 66, 255);
                } else {
                    put_px(&mut rgba, x, y, 255, 174, 112, 255);
                }
            }
        }
    }

    for y in 13..=19 {
        put_px(&mut rgba, 22, y, 10, 12, 16, 255);
    }

    put_px(&mut rgba, 24, 14, 255, 255, 255, 255);
    put_px(&mut rgba, 25, 14, 10, 12, 16, 255);

    egui::IconData {
        rgba,
        width: w as u32,
        height: h as u32,
    }
}

#[cfg(target_os = "windows")]
fn show_windows_error(msg: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            hwnd: *mut core::ffi::c_void,
            lp_text: *const u16,
            lp_caption: *const u16,
            u_type: u32,
        ) -> i32;
    }
    let text: Vec<u16> = msg.replace('\0', " ").encode_utf16().chain(Some(0)).collect();
    let caption: Vec<u16> = "fihhlab - Error".encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            0x10, // MB_ICONERROR
        );
    }
}

fn main() -> eframe::Result<()> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("DISPLAY").is_some() && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        // winit 0.30 does not implement file drag-and-drop on Wayland; use XWayland when available
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
        }
    }

    #[cfg(target_os = "windows")]
    std::panic::set_hook(Box::new(|info| {
        show_windows_error(&format!("fihhlab error:\n{}", info));
    }));

    let (client, sr, ports) = match init_audio_client() {
        Ok(res) => res,
        Err(e) => {
            #[cfg(target_os = "windows")]
            {
                show_windows_error(&format!("Could not initialize audio:\n{}", e));
                std::process::exit(1);
            }
            #[cfg(not(target_os = "windows"))]
            panic!("Could not initialize audio: {}", e);
        }
    };
    #[cfg(target_os = "windows")]
    let _ = ports;

    let (mut cmd_tx, cmd_rx) = RingBuffer::<TransportCmd>::new(64);
    let (midi_tx, midi_rx) = RingBuffer::<crate::midi_io::MidiRtEvent>::new(256);
    let (ui_tx, ui_rx) = RingBuffer::<UiTelemetry>::new(64);

    let default_slot_presets = [
        DrumPreset::IndieRock,
        DrumPreset::ClassicRock,
        DrumPreset::LofiBoomBap,
        DrumPreset::HeavyMetal,
    ];
    let default_slot_patterns = [
        default_slot_presets[0].pattern(),
        default_slot_presets[1].pattern(),
        default_slot_presets[2].pattern(),
        default_slot_presets[3].pattern(),
    ];

    let mut drums_engine = LoFiAcousticDrums::new();
    drums_engine.patterns = default_slot_patterns;
    drums_engine.active_slot = 0;

    let default_auto: [TrackAutomation; MAX_TRACKS] = std::array::from_fn(|_| TrackAutomation::default());

    let export_progress = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let export_stage = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));

    let engine = FihhlabEngine {
        #[cfg(target_os = "linux")]
        in_port: ports.in_port,
        #[cfg(target_os = "linux")]
        out_l: ports.out_l,
        #[cfg(target_os = "linux")]
        out_r: ports.out_r,
        cmd_rx,
        midi_rx,
        ui_tx,
        track_count: 4,
        current_project_file: None,
        tracks: vec![vec![0.0; MAX_SAMPLES]; MAX_TRACKS],
        peak_cache: vec![vec![0.0; TOTAL_BUCKETS]; MAX_TRACKS],
        audio_clips: Vec::new(),
        next_clip_id: 0,
        rec_start_sample: None,
        track_dsps: std::array::from_fn(|_| TrackChannelDsp::new(sr)),
        track_vsts: std::array::from_fn(|_| std::array::from_fn(|_| None)),
        vst_track_l: vec![vec![0.0; 4096]; MAX_TRACKS],
        vst_track_r: vec![vec![0.0; 4096]; MAX_TRACKS],
        track_auto: default_auto.clone(),
        master_auto: MasterAutomation::default(),
        undo_stack: Vec::new(),
        master_tape: MasterTapeDsp::new(),
        master_gain: 1.45,
        master_speed: 1.0,
        tape_reverse: false,
        tape_scrub_active: false,
        tape_scrub_target: 0.0,
        tape_velocity_slew: 0.0,
        input_gain: 1.5,
        active_track: 0,
        armed_track: None,
        armed_tracks: [false; MAX_TRACKS],
        muted: [false; MAX_TRACKS],
        soloed: [false; MAX_TRACKS],
        pans: [0.0; MAX_TRACKS],
        track_roles: [TrackRole::Standard; MAX_TRACKS],
        track_amp_presets: [0; MAX_TRACKS],
        track_vocal_presets: [0; MAX_TRACKS],
        synth_focus: false,
        drums_focus: false,
        tuner_focus: false,
        tuner_ring: vec![0.0; 2048],
        tuner_write_idx: 0,
        amp_scope_ring: [0.0; 64],
        amp_scope_idx: 0,
        drums: drums_engine,
        drum_slot_presets: default_slot_presets,
        drum_clips: Vec::new(),
        drum_audition: false,
        drum_audition_phase: 0,
        last_triggered_drum_step: None,
        playhead: 0,
        playhead_f64: 0.0,
        max_recorded: 0,
        view_seconds: 32.0,
        is_playing: false,
        is_recording: false,
        count_in_enabled: true,
        count_in_samples_left: 0,
        monitor_enabled: false,
        overdub_mode: false,
        metro_enabled: false,
        metro_volume: 0.75,
        metro_sound: 0,
        count_in_bars: 1,
        bpm: 120.0,
        loop_enabled: false,
        loop_bar_start: 0,
        loop_bar_end: 0,
        synth: OmnichordSynth::new(),
        track_synths: Box::new(std::array::from_fn(|_| OmnichordSynth::new())),
        synth_track: 0,
        track_synth_engine: [SynthEngine::Omnichord; MAX_TRACKS],
        track_synth_preset: [0; MAX_TRACKS],
        track_synth_params: [SynthEngine::Omnichord.default_params(); MAX_TRACKS],
        synth_sync_gen: 1,
        track_names: default_track_names(),
        midi_clips: Vec::new(),
        rec_midi_notes: Vec::new(),
        next_midi_clip_id: 0,
        last_created_midi_clip_id: None,
        midi_audition: false,
        midi_audition_clip_id: None,
        midi_audition_phase: 0,
        last_midi_audition_step: None,
        last_midi_play_step: [None; MAX_TRACKS],
        sample_rate: sr as f32,
        rec_latency_samples: 0,
        dirty: false,
        quit_ready: false,
        telemetry_counter: 0,
        cached_ui_peaks: [[0.0; WAVEFORM_BINS]; MAX_TRACKS],
        cached_peaks_view_s: 0.0,
        peaks_dirty: true,
        cached_audio_clips: Arc::new(Vec::new()),
        cached_drum_clips: Arc::new(Vec::new()),
        cached_midi_clips: Arc::new(Vec::new()),
        cached_track_names: Arc::new(default_track_names()),
        cached_track_auto: Arc::new(std::array::from_fn(|_| TrackAutomation::default())),
        cached_master_auto: Arc::new(MasterAutomation::default()),
        cached_project_file: None,
        pending_vst_restore: None,
        telem_snapshot_dirty: true,
        pending_banner: None,
        export_progress: export_progress.clone(),
        export_stage: export_stage.clone(),
    };

    let (
        _keep_alive,
        audio_router,
        mut available_inputs,
        mut available_outputs,
        mut selected_input,
        mut selected_out_l,
        mut selected_out_r,
    ) = match start_audio_engine(client, engine) {
        Ok(res) => res,
        Err(e) => {
            #[cfg(target_os = "windows")]
            {
                show_windows_error(&format!("Could not start audio engine:\n{}", e));
                std::process::exit(1);
            }
            #[cfg(not(target_os = "windows"))]
            panic!("Could not start audio engine: {}", e);
        }
    };

    // Restore last-used audio driver, I/O devices, buffer size, metronome, input trim & theme automatically on startup
    let mut initial_theme_mode = 0u8;
    let mut initial_metro_vol = 0.75f32;
    let mut initial_metro_sound = 0u8;
    let mut initial_count_in_bars = 1u8;
    let mut initial_input_gain = 1.0f32;
    let mut initial_ui_scale = 1.0f32;
    if let Some(saved) = SavedAudioSettings::load() {
        initial_theme_mode = saved.theme_mode;
        initial_metro_vol = saved.metro_volume;
        initial_metro_sound = saved.metro_sound;
        initial_count_in_bars = saved.count_in_bars;
        initial_input_gain = saved.input_gain;
        initial_ui_scale = saved.ui_scale;
        let _ = cmd_tx.push(TransportCmd::SetMetroVolume(initial_metro_vol));
        let _ = cmd_tx.push(TransportCmd::SetMetroSound(initial_metro_sound));
        let _ = cmd_tx.push(TransportCmd::SetCountInBars(initial_count_in_bars));
        let _ = cmd_tx.push(TransportCmd::SetInputGain(initial_input_gain));
        if AudioRouter::supports_asio() && saved.use_asio != audio_router.current_backend_is_asio() {
            audio_router.set_backend_asio(saved.use_asio);
            let (in_p, out_p) = audio_router.refresh_ports();
            available_inputs = in_p;
            available_outputs = out_p;
        }
        let mut need_apply = false;
        if !saved.input.is_empty() && available_inputs.iter().any(|p| p == &saved.input) {
            selected_input = saved.input.clone();
            need_apply = true;
        }
        if !saved.out_l.is_empty() && available_outputs.iter().any(|p| p == &saved.out_l) {
            selected_out_l = saved.out_l.clone();
            need_apply = true;
        }
        if !saved.out_r.is_empty() && available_outputs.iter().any(|p| p == &saved.out_r) {
            selected_out_r = saved.out_r.clone();
            need_apply = true;
        }
        let target_buf = if saved.buffer_size >= 64 && saved.buffer_size <= 4096 {
            saved.buffer_size
        } else {
            audio_router.current_buffer_size()
        };
        if need_apply || target_buf != audio_router.current_buffer_size() {
            let _ = audio_router.apply_routing_and_buffer(
                &available_inputs,
                &available_outputs,
                &selected_input,
                &selected_out_l,
                &selected_out_r,
                target_buf,
            );
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_min_inner_size([920.0, 560.0])
            .with_inner_size([1280.0, 720.0])
            .with_maximized(true)
            .with_title("fihhlab")
            .with_icon(build_fish_icon()),
        #[cfg(target_os = "windows")]
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    let default_fx = [TrackFxSettings::default(); MAX_TRACKS];

    let initial_buffer_size = audio_router.current_buffer_size();
    let active_sr = audio_router.current_sample_rate();
    let (bg_cmd_tx, bg_cmd_rx) = std::sync::mpsc::channel::<TransportCmd>();
    let (bg_banner_tx, bg_banner_rx) = std::sync::mpsc::channel::<String>();

    let mut app = FihhlabApp {
        cmd_tx,
        ui_rx,
        midi_manager: crate::midi_io::MidiInputManager::new(midi_tx),
        midi_last_seen_seq: 0,
        midi_led_until: None,
        bg_cmd_tx,
        bg_cmd_rx,
        bg_banner_tx,
        bg_banner_rx,
        telemetry: UiTelemetry {
            track_count: 4,
            current_project_file: None,
            playhead: 0,
            view_seconds: 32.0,
            is_playing: false,
            is_recording: false,
            count_in_enabled: true,
            count_in_beat: 0,
            monitor_enabled: false,
            overdub_mode: false,
            metro_enabled: false,
            bpm: 120.0,
            loop_enabled: false,
            loop_start: 0,
            loop_end: 0,
            active_track: 0,
            armed_track: None,
        armed_tracks: [false; MAX_TRACKS],
            muted: [false; MAX_TRACKS],
            soloed: [false; MAX_TRACKS],
            pans: [0.0; MAX_TRACKS],
            track_fx: default_fx,
            track_roles: [TrackRole::Standard; MAX_TRACKS],
            track_amp_presets: [0; MAX_TRACKS],
            track_vocal_presets: [0; MAX_TRACKS],
            track_auto: Arc::new(default_auto),
            master_auto: Arc::new(MasterAutomation::default()),
            master_tape_enabled: true,
            master_drive: 1.25,
            master_grain: 0.0,
            master_gain: 1.45,
            master_speed: 1.0,
            tape_reverse: false,
            tape_velocity: 0.0,
            tape_scrub_active: false,
            drum_current_step: None,
            drum_active_slot: 0,
            drum_playing_slot: None,
            drum_audition: false,
            drum_kit_mode: DrumKitMode::Lofi,
            drum_slot_presets: default_slot_presets,
            drum_patterns: default_slot_patterns,
            drum_clips: Arc::new(Vec::new()),
            audio_clips: Arc::new(Vec::new()),
            midi_clips: Arc::new(Vec::new()),
            midi_audition: false,
            midi_audition_clip_id: None,
            midi_audition_step: None,
            last_created_midi_clip_id: None,
            track_names: Arc::new(default_track_names()),
            pending_vst_restore: None,
            dirty: false,
            quit_ready: false,
            input_peak: 0.0,
            master_peak: 0.0,
            master_peak_l: 0.0,
            master_peak_r: 0.0,
            track_peaks: [0.0; MAX_TRACKS],
            track_peaks_l: [0.0; MAX_TRACKS],
            track_peaks_r: [0.0; MAX_TRACKS],
            amp_scope: [0.0; 64],
            tuner_samples: [0.0; 2048],
            peaks: [[0.0; WAVEFORM_BINS]; MAX_TRACKS],
            status_banner: None,
            synth_sync_gen: 1,
            synth_engine: SynthEngine::Omnichord,
            track_synth_engine: [SynthEngine::Omnichord; MAX_TRACKS],
            track_synth_preset: [0; MAX_TRACKS],
            track_synth_params: [SynthEngine::Omnichord.default_params(); MAX_TRACKS],
        },
        sample_rate: active_sr,
        reel_angle: 0.0,
        tape_scrub_dragging: false,
        tape_drag_reel: None,
        tape_last_angle: 0.0,
        tape_drag_vel: 0.0,
        tape_flick_peak: 0.0,
        current_tab: ScreenTab::Tracks,
        audio_router,
        available_inputs,
        available_outputs,
        selected_input,
        selected_out_l,
        selected_out_r,
        buffer_size: initial_buffer_size,
        show_audio_settings: false,
        remote_server: remote::RemoteServer::new(),
        settings_tab: ui::SettingsTab::Audio,
        theme_mode: ui::UiThemeMode::from_u8(initial_theme_mode),
        metro_volume: initial_metro_vol,
        metro_sound: initial_metro_sound,
        count_in_bars: initial_count_in_bars,
        input_gain_ui: initial_input_gain,
        ui_scale: initial_ui_scale,
        fish_icon_tex: None,
        show_launcher: true,
        session_started: false,
        launcher_tab: LauncherTab::New,
        launcher_track_choice: 4,
        show_export_modal: false,
        is_exporting: false,
        export_progress,
        export_stage,
        export_filename: "my_song".to_string(),
        export_format: ExportFormat::Wav,
        export_options: ExportOptions::default(),
        show_import_modal: false,
        import_path: String::new(),
        available_import_files: Vec::new(),
        show_save_modal: false,
        show_load_modal: false,
        project_filename: "untitled".to_string(),
        overwrite_confirmed: false,
        available_fihh_files: Vec::new(),
        show_close_confirm: false,
        allow_quit: false,
        snap_enabled: true,
        automation_mode: false,
        track_auto_param: [TrackAutoParam::Vol; MAX_TRACKS],
        master_auto_param: MasterAutoParam::Speed,
        dragging_auto_point: None,
        ruler_drag_start_bar: None,
        context_menu_target: None,
        selected_audio_clip_id: None,
        selected_drum_clip_index: None,
        selected_midi_clip_id: None,
        multi_selected_audio_clips: Vec::new(),
        multi_selected_drum_clips: Vec::new(),
        multi_selected_midi_clips: Vec::new(),
        timeline_marquee_start: None,
        group_loop_anchor: None,
        group_move_anchor: None,
        copied_audio_clip: None,
        dragging_clip_offset: None,
        looping_clip_id: None,
        trimming_clip_edge: None,
        fading_clip_edge: None,
        dragging_drum_clip: None,
        resizing_drum_clip: None,
        dragging_midi_clip: None,
        resizing_midi_clip: None,
        looping_midi_clip: None,
        rack_selected_track: 0,
        rack_fx_open: None,
        rack_vst_mode: false,
        vst_catalog: Vec::new(),
        vst_scanned: false,
        vst_search_query: String::new(),
        vst_format_filter: None,
        vst_param_query: String::new(),
        vst_picker_slot: None,
        vst_edit_slot: None,
        track_vst_ui: std::array::from_fn(|_| std::array::from_fn(|_| None)),
        pending_role_change: None,
        selected_vocal_preset: [0; MAX_TRACKS],
        selected_amp_preset: [0; MAX_TRACKS],
        track_fx_ui: default_fx,
        master_drive_ui: 1.25,
        master_grain_ui: 0.0,
        master_gain_ui: 1.45,
        master_speed_ui: 1.0,
        synth_engine: SynthEngine::Omnichord,
        show_synth_instruments_modal: false,
        synth_carousel_idx: 0,
        synth_carousel_drag_px: 0.0,
        show_amp_presets_modal: false,
        amp_carousel_idx: 0,
        amp_carousel_drag_px: 0.0,
        amp_carousel_cat: None,
        custom_amp_presets: crate::presets::CustomAmpPreset::load_all(),
        show_save_custom_amp: false,
        custom_amp_name: String::new(),
        show_add_pedal_modal: false,
        fx_sync_hold_frames: 0,
        dragging_pedal_slot: None,
        synth_search_query: String::new(),
        amp_search_query: String::new(),
        drum_search_query: String::new(),
        vocal_search_query: String::new(),
        pending_synth_switch: None,
        synth_sync_gen_seen: 1,
        synth_ui_track: 0,
        track_synth_engine: [SynthEngine::Omnichord; MAX_TRACKS],
        track_synth_preset: [0; MAX_TRACKS],
        track_synth_params: [SynthEngine::Omnichord.default_params(); MAX_TRACKS],
        synth_preset_bank: [0; SYNTH_ENGINE_COUNT],
        synth_params_bank: std::array::from_fn(|i| SynthEngine::ALL[i].default_params()),
        synth_baseline_bank: std::array::from_fn(|i| SynthEngine::ALL[i].default_params()),
        synth_octave: 4,
        synth_sustain: false,
        synth_sustain_latched: false,
        synth_osc2_interval: SynthEngine::Omnichord.default_params().osc2_interval,
        synth_filter_24db: SynthEngine::Omnichord.default_params().filter_24db,
        synth_noise: SynthEngine::Omnichord.default_params().noise_level,
        poly_notes_down: [false; 128],
        orchid: crate::ui::orchid::OrchidState::default(),
        roll_orchid: crate::ui::orchid::OrchidState {
            bass_on: false,
            ..crate::ui::orchid::OrchidState::default()
        },
        synth_reso: SynthEngine::Omnichord.default_params().resonance,
        synth_mod_rate: SynthEngine::Omnichord.default_params().mod_rate,
        synth_mod_depth: SynthEngine::Omnichord.default_params().mod_depth,
        synth_attack: SynthEngine::Omnichord.default_params().attack,
        synth_wave: SynthEngine::Omnichord.default_params().osc_wave,
        synth_sub: SynthEngine::Omnichord.default_params().sub_level,
        synth_filter_env: SynthEngine::Omnichord.default_params().filter_env_amt,
        synth_drive: SynthEngine::Omnichord.default_params().drive,
        synth_lfo_target: SynthEngine::Omnichord.default_params().lfo_target,
        synth_glide: SynthEngine::Omnichord.default_params().glide,
        synth_mono: SynthEngine::Omnichord.default_params().mono_mode,
        chord_root: 60,
        chord_quality: ChordQuality::Major,
        chord_held_ui: false,
        last_strummed_string: None,
        string_flash: [0.0; STRUM_STRINGS],
        synth_vol: SynthEngine::Omnichord.default_params().volume,
        synth_rel: SynthEngine::Omnichord.default_params().release_speed,
        synth_color: SynthEngine::Omnichord.default_params().color,
        synth_detune: SynthEngine::Omnichord.default_params().detune,
        drum_active_slot: 0,
        drum_slot_presets: default_slot_presets,
        drum_slot_patterns: default_slot_patterns,
        drum_preset: default_slot_presets[0],
        drum_pattern: default_slot_patterns[0],
        drum_tone: 0.55,
        drum_swing: 0.08,
        drum_vol: 0.85,
        drum_kit_mode: DrumKitMode::Lofi,
        tuner_preset: TunerPreset::Chromatic,
        tuner_locked_string: None,
        tuner_smoothed_midi: None,
        tuner_hold_frames: 0,
        bpm_ui: 120.0,
        status_msg: String::new(),
        status_timer: None,
        notes_text: String::new(),
        notes_zoom: 1.0,
        notes_last_tab_press: None,
        show_notes_modal: false,
        show_piano_roll: false,
        midi_zoom: 1.0,
        midi_base_octave: 3,
        midi_grid_div: 2,
        midi_note_len: 2,
        midi_drag_resize: None,
        midi_group_resize_orig: Vec::new(),
        midi_group_resize_anchor_end: 0,
        midi_group_move_orig: Vec::new(),
        midi_group_move_anchor: None,
        midi_drawing_note: None,
        midi_selected_notes: Vec::new(),
        midi_marquee_start: None,
        midi_audition_key: None,
        midi_show_chords: false,
        midi_chord_tab: 0,
        midi_chord_root: 0,
        midi_chord_type: 0,
        midi_arp_rate: 1,
        midi_arp_mode: 0,
        midi_arp_octaves: 1,
        midi_arp_source_clip: None,
        midi_audition_chord: Vec::new(),
        renaming_track: None,
        rename_track_buf: String::new(),
        last_autosave_time: std::time::Instant::now(),
        tracks_drop_geo: None,
        tracks_view_start_sec: 0.0,
        tracks_follow_playhead: true,
        tracks_hscroll_drag: None,
        has_crash_recovery: crate::types::recovery_file_path().exists(),
        updater: crate::updater::UpdaterHandle::new(),
        update_prompt_dismissed: false,
    };

    crate::updater::cleanup_old_binary();
    app.updater.check_async(true);
    app.scan_fihh_projects();

    // Open .fihh file directly if launched via file association / CLI arg
    if let Some(arg_path) = std::env::args().nth(1) {
        if arg_path.to_ascii_lowercase().ends_with(".fihh") && std::path::Path::new(&arg_path).exists() {
            let _ = app.cmd_tx.push(TransportCmd::LoadProject { path: arg_path });
            app.session_started = true;
            app.show_launcher = false;
            app.switch_tab(ScreenTab::Tracks);
        }
    }

    let res = eframe::run_native(
        "fihhlab",
        options,
        Box::new(|cc| {
            FihhlabApp::setup_pixel_font(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    );
    #[cfg(target_os = "windows")]
    if let Err(ref e) = res {
        show_windows_error(&format!("Failed to open graphics window:\n{}", e));
    }
    res
}