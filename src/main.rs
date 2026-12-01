mod drums;
mod dsp;
mod engine;
mod synth;
mod types;
mod ui;

use crate::drums::{DrumPreset, LoFiAcousticDrums, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES};
use crate::dsp::{MasterTapeDsp, TrackChannelDsp};
use crate::engine::FihhlabEngine;
use crate::synth::OmnichordSynth;
use crate::types::{
    ChordQuality, ExportFormat, TrackFxSettings, TransportCmd, UiTelemetry, MAX_SAMPLES, MAX_TRACKS,
    STRUM_STRINGS, TOTAL_BUCKETS, WAVEFORM_BINS,
};
use crate::ui::{FihhlabApp, LauncherTab, ScreenTab};
use eframe::egui;
use jack::{AudioIn, AudioOut, Client, ClientOptions};
use rtrb::RingBuffer;

/// Genera un ícono RGBA de 32x32 con forma de pez estilizado para la barra de tareas y ventana
fn build_fish_icon() -> egui::IconData {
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

    // Fondo circular oscuro
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            if dx * dx + dy * dy <= 15.0 * 15.0 {
                put_px(&mut rgba, x, y, 10, 12, 16, 255);
            }
        }
    }

    // Cola naranja intensa con muesca central
    for x in 3..=10 {
        let half_h = ((11 - x) as f32 * 0.85).ceil() as i32;
        for dy in -half_h..=half_h {
            if x <= 5 && dy.abs() <= 1 {
                continue;
            }
            put_px(&mut rgba, x, 16 + dy, 235, 82, 28, 255);
        }
    }

    // Aleta dorsal naranja cálido
    for i in 0..6 {
        let fx = 14 + i;
        let top_y = 10 - (i / 2);
        for fy in top_y..=11 {
            put_px(&mut rgba, fx, fy, 255, 132, 52, 255);
        }
    }

    // Aleta inferior naranja
    for i in 0..4 {
        let fx = 15 + i;
        for fy in 21..=(22 + (i / 2)) {
            put_px(&mut rgba, fx, fy, 235, 82, 28, 255);
        }
    }

    // Cuerpo del pez en tonos naranjas (lomo más intenso, vientre más claro)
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

    // Línea de branquia
    for y in 13..=19 {
        put_px(&mut rgba, 22, y, 10, 12, 16, 255);
    }

    // Ojo del pez
    put_px(&mut rgba, 24, 14, 255, 255, 255, 255);
    put_px(&mut rgba, 25, 14, 10, 12, 16, 255);

    egui::IconData {
        rgba,
        width: w as u32,
        height: h as u32,
    }
}

fn main() -> eframe::Result<()> {
    let (client, _status) =
        Client::new("fihhlab", ClientOptions::NO_START_SERVER).expect("PipeWire/JACK no activo");

    let sr = client.sample_rate() as usize;
    let in_port = client.register_port("in_mono", AudioIn::default()).unwrap();
    let out_l = client.register_port("out_l", AudioOut::default()).unwrap();
    let out_r = client.register_port("out_r", AudioOut::default()).unwrap();

    let (cmd_tx, cmd_rx) = RingBuffer::<TransportCmd>::new(64);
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

    let engine = FihhlabEngine {
        in_port,
        out_l,
        out_r,
        cmd_rx,
        ui_tx,
        track_count: 4,
        current_project_file: None,
        tracks: vec![vec![0.0; MAX_SAMPLES]; MAX_TRACKS],
        peak_cache: vec![vec![0.0; TOTAL_BUCKETS]; MAX_TRACKS],
        audio_clips: Vec::new(),
        next_clip_id: 0,
        rec_start_sample: None,
        track_dsps: std::array::from_fn(|_| TrackChannelDsp::new(sr)),
        master_tape: MasterTapeDsp::new(),
        master_speed: 1.0,
        gate_env: 0.0,
        active_track: 0,
        armed_track: None,
        muted: [false; MAX_TRACKS],
        soloed: [false; MAX_TRACKS],
        pans: [0.0; MAX_TRACKS],
        synth_focus: false,
        drums_focus: false,
        drums: drums_engine,
        drum_slot_presets: default_slot_presets,
        drum_clips: Vec::new(),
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
        bpm: 120.0,
        loop_enabled: false,
        loop_bar_start: 0,
        loop_bar_end: 0,
        synth: OmnichordSynth::new(),
        sample_rate: sr as f32,
        dirty: false,
        quit_ready: false,
        telemetry_counter: 0,
        pending_banner: None,
    };

    let active_client = client.activate_async((), engine).unwrap();

    let available_inputs: Vec<String> = active_client
        .as_client()
        .ports(None, None, jack::PortFlags::IS_OUTPUT)
        .into_iter()
        .filter(|p| !p.starts_with("fihhlab:"))
        .collect();

    let available_outputs: Vec<String> = active_client
        .as_client()
        .ports(None, None, jack::PortFlags::IS_INPUT)
        .into_iter()
        .filter(|p| !p.starts_with("fihhlab:"))
        .collect();

    let mut selected_input = String::new();
    let mut selected_out_l = String::new();
    let mut selected_out_r = String::new();

    if let Some(mic) = available_inputs.iter().find(|p| p.contains("capture")) {
        selected_input = mic.clone();
        let _ = active_client.as_client().connect_ports_by_name(mic, "fihhlab:in_mono");
    }
    let playbacks: Vec<_> = available_outputs.iter().filter(|p| p.contains("playback")).collect();
    if playbacks.len() >= 2 {
        selected_out_l = playbacks[0].clone();
        selected_out_r = playbacks[1].clone();
        let _ = active_client.as_client().connect_ports_by_name("fihhlab:out_l", playbacks[0]);
        let _ = active_client.as_client().connect_ports_by_name("fihhlab:out_r", playbacks[1]);
    }

    let (jack_ctrl, _) = Client::new("fihhlab_ctrl", ClientOptions::NO_START_SERVER).unwrap();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1020.0, 580.0])
            .with_title("fihhlab")
            .with_icon(build_fish_icon()),
        ..Default::default()
    };

    let default_fx = [TrackFxSettings::default(); MAX_TRACKS];

    let mut app = FihhlabApp {
        cmd_tx,
        ui_rx,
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
            muted: [false; MAX_TRACKS],
            soloed: [false; MAX_TRACKS],
            pans: [0.0; MAX_TRACKS],
            track_fx: default_fx,
            master_tape_enabled: true,
            master_drive: 1.25,
            master_grain: 0.0,
            master_speed: 1.0,
            drum_current_step: None,
            drum_active_slot: 0,
            drum_slot_presets: default_slot_presets,
            drum_clips: Vec::new(),
            audio_clips: Vec::new(),
            dirty: false,
            quit_ready: false,
            input_peak: 0.0,
            peaks: [[0.0; WAVEFORM_BINS]; MAX_TRACKS],
            status_banner: None,
        },
        sample_rate: sr as f32,
        reel_angle: 0.0,
        current_tab: ScreenTab::Tracks,
        jack_ctrl,
        available_inputs,
        available_outputs,
        selected_input,
        selected_out_l,
        selected_out_r,
        show_audio_settings: false,
        show_launcher: true,
        launcher_tab: LauncherTab::New,
        launcher_track_choice: 4,
        show_export_modal: false,
        export_filename: "mi_cancion".to_string(),
        export_format: ExportFormat::Wav,
        show_save_modal: false,
        show_load_modal: false,
        project_filename: "untitled".to_string(),
        overwrite_confirmed: false,
        available_fihh_files: Vec::new(),
        show_close_confirm: false,
        allow_quit: false,
        snap_enabled: true,
        ruler_drag_start_bar: None,
        context_menu_target: None,
        selected_audio_clip_id: None,
        copied_audio_clip: None,
        dragging_clip_offset: None,
        looping_clip_id: None,
        rack_selected_track: 0,
        track_fx_ui: default_fx,
        master_drive_ui: 1.25,
        master_grain_ui: 0.0,
        master_speed_ui: 1.0,
        chord_root: 60,
        chord_quality: ChordQuality::Major,
        chord_held_ui: false,
        last_strummed_string: None,
        string_flash: [0.0; STRUM_STRINGS],
        synth_vol: 0.45,
        synth_rel: 0.00014,
        synth_color: 0.55,
        synth_detune: 0.25,
        drum_active_slot: 0,
        drum_slot_presets: default_slot_presets,
        drum_slot_patterns: default_slot_patterns,
        drum_preset: default_slot_presets[0],
        drum_pattern: default_slot_patterns[0],
        drum_edit_bar: 0,
        drum_tone: 0.55,
        drum_swing: 0.08,
        drum_vol: 0.85,
        bpm_ui: 120.0,
        status_msg: String::new(),
        status_timer: None,
    };

    app.scan_fihh_projects();

    eframe::run_native(
        "fihhlab",
        options,
        Box::new(|cc| {
            FihhlabApp::setup_pixel_font(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}