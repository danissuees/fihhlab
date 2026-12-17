use crate::drums::DRUM_VOICES;
use crate::types::projects_dir;
use midir::{Ignore, MidiInput, MidiInputConnection};
use rtrb::Producer;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const DEFAULT_DRUM_PAD_NOTES: [u8; DRUM_VOICES] = [
    36, // 0: KICK (C1)
    38, // 1: SNARE (D1)
    42, // 2: CHH (F#1)
    46, // 3: OHH (A#1)
    39, // 4: CLAP / RIM (D#1)
    45, // 5: TOM / PERC (A1)
];

pub const DRUM_PAD_NAMES: [&str; DRUM_VOICES] = crate::drums::DRUM_VOICE_NAMES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiRouting {
    Auto,  // Follows active tab (Drums tab -> Drum Pads, otherwise Synth)
    Synth, // Always route notes to Synth
    Drums, // Always route notes to Drum Pads
}

impl MidiRouting {
    pub fn label(self) -> &'static str {
        match self {
            MidiRouting::Auto => "AUTO",
            MidiRouting::Synth => "SYNTH",
            MidiRouting::Drums => "DRUMS",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => MidiRouting::Synth,
            2 => MidiRouting::Drums,
            _ => MidiRouting::Auto,
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            MidiRouting::Auto => 0,
            MidiRouting::Synth => 1,
            MidiRouting::Drums => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiBindTarget {
    Play,
    Stop,
    Record,
    Loop,
    Undo,
    MasterVol,
    TapeDrive,
    TapeSpeed,
    ActiveTrackVol,
    ActiveTrackPan,
    SynthCutoff,
    SynthReso,
    SynthAttack,
    SynthRelease,
    DrumPad(usize),
}

impl MidiBindTarget {
    pub const CC_TARGETS: [MidiBindTarget; 14] = [
        MidiBindTarget::Play,
        MidiBindTarget::Stop,
        MidiBindTarget::Record,
        MidiBindTarget::Loop,
        MidiBindTarget::Undo,
        MidiBindTarget::MasterVol,
        MidiBindTarget::TapeDrive,
        MidiBindTarget::TapeSpeed,
        MidiBindTarget::ActiveTrackVol,
        MidiBindTarget::ActiveTrackPan,
        MidiBindTarget::SynthCutoff,
        MidiBindTarget::SynthReso,
        MidiBindTarget::SynthAttack,
        MidiBindTarget::SynthRelease,
    ];

    pub fn label(self) -> String {
        match self {
            MidiBindTarget::Play => "PLAY".to_string(),
            MidiBindTarget::Stop => "STOP".to_string(),
            MidiBindTarget::Record => "REC".to_string(),
            MidiBindTarget::Loop => "LOOP".to_string(),
            MidiBindTarget::Undo => "UNDO".to_string(),
            MidiBindTarget::MasterVol => "MASTER VOL".to_string(),
            MidiBindTarget::TapeDrive => "TAPE DRIVE".to_string(),
            MidiBindTarget::TapeSpeed => "TAPE SPEED".to_string(),
            MidiBindTarget::ActiveTrackVol => "TRACK VOL".to_string(),
            MidiBindTarget::ActiveTrackPan => "TRACK PAN".to_string(),
            MidiBindTarget::SynthCutoff => "SYNTH CUTOFF".to_string(),
            MidiBindTarget::SynthReso => "SYNTH RESO".to_string(),
            MidiBindTarget::SynthAttack => "SYNTH ATK".to_string(),
            MidiBindTarget::SynthRelease => "SYNTH REL".to_string(),
            MidiBindTarget::DrumPad(i) => {
                format!("PAD {:02} {}", i + 1, DRUM_PAD_NAMES.get(i).copied().unwrap_or("PAD"))
            }
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            MidiBindTarget::Play => "play",
            MidiBindTarget::Stop => "stop",
            MidiBindTarget::Record => "rec",
            MidiBindTarget::Loop => "loop",
            MidiBindTarget::Undo => "undo",
            MidiBindTarget::MasterVol => "master_vol",
            MidiBindTarget::TapeDrive => "tape_drive",
            MidiBindTarget::TapeSpeed => "tape_speed",
            MidiBindTarget::ActiveTrackVol => "track_vol",
            MidiBindTarget::ActiveTrackPan => "track_pan",
            MidiBindTarget::SynthCutoff => "synth_cutoff",
            MidiBindTarget::SynthReso => "synth_reso",
            MidiBindTarget::SynthAttack => "synth_atk",
            MidiBindTarget::SynthRelease => "synth_rel",
            MidiBindTarget::DrumPad(_) => "pad",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "play" => Some(MidiBindTarget::Play),
            "stop" => Some(MidiBindTarget::Stop),
            "rec" => Some(MidiBindTarget::Record),
            "loop" => Some(MidiBindTarget::Loop),
            "undo" => Some(MidiBindTarget::Undo),
            "master_vol" => Some(MidiBindTarget::MasterVol),
            "tape_drive" => Some(MidiBindTarget::TapeDrive),
            "tape_speed" => Some(MidiBindTarget::TapeSpeed),
            "track_vol" => Some(MidiBindTarget::ActiveTrackVol),
            "track_pan" => Some(MidiBindTarget::ActiveTrackPan),
            "synth_cutoff" => Some(MidiBindTarget::SynthCutoff),
            "synth_reso" => Some(MidiBindTarget::SynthReso),
            "synth_atk" => Some(MidiBindTarget::SynthAttack),
            "synth_rel" => Some(MidiBindTarget::SynthRelease),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcMapping {
    pub cc: u8,
    pub target: MidiBindTarget,
}

#[derive(Debug, Clone)]
pub struct MidiConfig {
    pub selected_port: String,
    pub track_enabled: bool,
    pub remote_enabled: bool,
    pub channel_filter: u8, // 0 = ALL, 1..=16 = specific MIDI channel
    pub routing: MidiRouting,
    pub transpose: i8, // -24..=24
    pub drum_pad_notes: [u8; DRUM_VOICES],
    pub cc_mappings: Vec<MidiCcMapping>,
}

impl Default for MidiConfig {
    fn default() -> Self {
        Self {
            selected_port: String::new(),
            track_enabled: true,
            remote_enabled: true,
            channel_filter: 0,
            routing: MidiRouting::Auto,
            transpose: 0,
            drum_pad_notes: DEFAULT_DRUM_PAD_NOTES,
            cc_mappings: vec![
                MidiCcMapping { cc: 74, target: MidiBindTarget::SynthCutoff },
                MidiCcMapping { cc: 71, target: MidiBindTarget::SynthReso },
                MidiCcMapping { cc: 73, target: MidiBindTarget::SynthAttack },
                MidiCcMapping { cc: 72, target: MidiBindTarget::SynthRelease },
                MidiCcMapping { cc: 7, target: MidiBindTarget::ActiveTrackVol },
                MidiCcMapping { cc: 10, target: MidiBindTarget::ActiveTrackPan },
            ],
        }
    }
}

impl MidiConfig {
    pub fn config_path() -> PathBuf {
        let dir = projects_dir();
        let _ = std::fs::create_dir_all(&dir);
        dir.join("midi_config.txt")
    }

    pub fn load() -> Self {
        let mut cfg = Self::default();
        let Ok(text) = std::fs::read_to_string(Self::config_path()) else {
            return cfg;
        };
        let mut loaded_ccs = Vec::new();
        let mut saw_cc = false;
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "port" => cfg.selected_port = v.to_string(),
                "track" => cfg.track_enabled = v != "0",
                "remote" => cfg.remote_enabled = v != "0",
                "channel" => cfg.channel_filter = v.parse::<u8>().unwrap_or(0).min(16),
                "routing" => cfg.routing = MidiRouting::from_u8(v.parse::<u8>().unwrap_or(0)),
                "transpose" => cfg.transpose = v.parse::<i8>().unwrap_or(0).clamp(-24, 24),
                "pads" => {
                    for (i, tok) in v.split(',').enumerate() {
                        if i < DRUM_VOICES {
                            if let Ok(n) = tok.trim().parse::<u8>() {
                                cfg.drum_pad_notes[i] = n.min(127);
                            }
                        }
                    }
                }
                "cc" => {
                    saw_cc = true;
                    if let Some((cc_s, tgt_s)) = v.split_once(':') {
                        if let (Ok(cc), Some(target)) = (cc_s.trim().parse::<u8>(), MidiBindTarget::from_code(tgt_s.trim())) {
                            if cc <= 127 {
                                loaded_ccs.push(MidiCcMapping { cc, target });
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if saw_cc {
            cfg.cc_mappings = loaded_ccs;
        }
        cfg
    }

    pub fn save(&self) {
        let pads_str = self
            .drum_pad_notes
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mut out = format!(
            "port={}\ntrack={}\nremote={}\nchannel={}\nrouting={}\ntranspose={}\npads={}\n",
            self.selected_port,
            if self.track_enabled { 1 } else { 0 },
            if self.remote_enabled { 1 } else { 0 },
            self.channel_filter,
            self.routing.as_u8(),
            self.transpose,
            pads_str,
        );
        for m in &self.cc_mappings {
            out.push_str(&format!("cc={}:{}\n", m.cc, m.target.code()));
        }
        let _ = std::fs::write(Self::config_path(), out);
    }

    pub fn cc_for(&self, target: MidiBindTarget) -> Option<u8> {
        self.cc_mappings.iter().find(|m| m.target == target).map(|m| m.cc)
    }

    pub fn bind_cc(&mut self, target: MidiBindTarget, cc: u8) {
        self.cc_mappings.retain(|m| m.target != target && m.cc != cc);
        self.cc_mappings.push(MidiCcMapping { cc, target });
    }

    pub fn unbind_cc(&mut self, target: MidiBindTarget) {
        self.cc_mappings.retain(|m| m.target != target);
    }
}

/// Lock-free real-time MIDI events pushed directly from the OS MIDI thread to the audio engine.
#[derive(Debug, Clone, Copy)]
pub enum MidiRtEvent {
    NoteOn { note: u8, vel: u8, routing: MidiRouting, pad_idx: Option<usize> },
    NoteOff { note: u8 },
    Sustain { down: bool },
    Control { target: MidiBindTarget, value_norm: f32, pressed: bool },
}

pub fn midi_note_name(note: u8) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let oct = (note as i32 / 12) - 1;
    format!("{}{}", NAMES[(note % 12) as usize], oct)
}

pub fn list_midi_inputs() -> Vec<String> {
    let Ok(mut midi_in) = MidiInput::new("fihhlab_scan") else {
        return Vec::new();
    };
    midi_in.ignore(Ignore::None);
    midi_in
        .ports()
        .iter()
        .filter_map(|p| midi_in.port_name(p).ok())
        .collect()
}

struct SharedMidiState {
    config: MidiConfig,
    learn_target: Option<MidiBindTarget>,
    last_msg: String,
    tx: Producer<MidiRtEvent>,
}

pub struct MidiInputManager {
    pub available_ports: Vec<String>,
    pub connected_port: Option<String>,
    pub last_error: Option<String>,
    shared: Arc<Mutex<SharedMidiState>>,
    activity_seq: Arc<AtomicU64>,
    _conn: Option<MidiInputConnection<()>>,
}

impl MidiInputManager {
    pub fn new(tx: Producer<MidiRtEvent>) -> Self {
        let cfg = MidiConfig::load();
        let ports = list_midi_inputs();
        let shared = Arc::new(Mutex::new(SharedMidiState {
            config: cfg.clone(),
            learn_target: None,
            last_msg: "IDLE".to_string(),
            tx,
        }));
        let mut mgr = Self {
            available_ports: ports,
            connected_port: None,
            last_error: None,
            shared,
            activity_seq: Arc::new(AtomicU64::new(0)),
            _conn: None,
        };
        // Auto-connect saved port if available, or first non-through hardware port
        let target_port = if !cfg.selected_port.is_empty()
            && mgr.available_ports.iter().any(|p| p == &cfg.selected_port)
        {
            Some(cfg.selected_port)
        } else {
            mgr.available_ports
                .iter()
                .find(|p| !p.to_ascii_lowercase().contains("midi through"))
                .cloned()
        };
        if let Some(p) = target_port {
            let _ = mgr.connect_port(&p);
        }
        mgr
    }

    pub fn refresh_ports(&mut self) {
        self.available_ports = list_midi_inputs();
        if let Some(ref cur) = self.connected_port {
            if !self.available_ports.iter().any(|p| p == cur) {
                self.disconnect();
            }
        }
    }

    pub fn config_snapshot(&self) -> MidiConfig {
        self.shared
            .lock()
            .map(|s| s.config.clone())
            .unwrap_or_default()
    }

    pub fn update_config(&self, f: impl FnOnce(&mut MidiConfig)) {
        if let Ok(mut s) = self.shared.lock() {
            f(&mut s.config);
            s.config.save();
        }
    }

    pub fn start_learn(&self, target: MidiBindTarget) {
        if let Ok(mut s) = self.shared.lock() {
            s.learn_target = Some(target);
        }
    }

    pub fn cancel_learn(&self) {
        if let Ok(mut s) = self.shared.lock() {
            s.learn_target = None;
        }
    }

    pub fn learning_target(&self) -> Option<MidiBindTarget> {
        self.shared.lock().ok().and_then(|s| s.learn_target)
    }

    pub fn activity_seq(&self) -> u64 {
        self.activity_seq.load(Ordering::Relaxed)
    }

    pub fn last_message(&self) -> String {
        self.shared
            .lock()
            .map(|s| s.last_msg.clone())
            .unwrap_or_default()
    }

    pub fn disconnect(&mut self) {
        self._conn = None;
        self.connected_port = None;
    }

    pub fn connect_port(&mut self, port_name: &str) -> Result<(), String> {
        self.disconnect();
        self.last_error = None;
        let mut midi_in = MidiInput::new("fihhlab_in").map_err(|e| format!("MIDI INIT ERR: {}", e))?;
        midi_in.ignore(Ignore::None);
        let ports = midi_in.ports();
        let Some(port) = ports
            .into_iter()
            .find(|p| midi_in.port_name(p).ok().as_deref() == Some(port_name))
        else {
            let err = format!("MIDI PORT NOT FOUND: {}", port_name);
            self.last_error = Some(err.clone());
            return Err(err);
        };

        let shared = self.shared.clone();
        let seq = self.activity_seq.clone();
        let conn = midi_in
            .connect(
                &port,
                "fihhlab-midi-in",
                move |_stamp, msg, _| {
                    if msg.is_empty() {
                        return;
                    }
                    let status = msg[0];
                    if status >= 0xF0 {
                        return; // Ignore realtime clock / sysex spam
                    }
                    let kind = status & 0xF0;
                    let ch = (status & 0x0F) + 1; // 1..=16
                    let d1 = msg.get(1).copied().unwrap_or(0) & 0x7F;
                    let d2 = msg.get(2).copied().unwrap_or(0) & 0x7F;

                    seq.fetch_add(1, Ordering::Relaxed);
                    let Ok(mut st) = shared.lock() else {
                        return;
                    };

                    if st.config.channel_filter > 0 && st.config.channel_filter != ch {
                        return;
                    }

                    // Handle MIDI Learn first
                    if let Some(learn) = st.learn_target {
                        match (learn, kind) {
                            (MidiBindTarget::DrumPad(pad_i), 0x90) if d2 > 0 => {
                                if pad_i < DRUM_VOICES {
                                    st.config.drum_pad_notes[pad_i] = d1;
                                    st.config.save();
                                    st.last_msg = format!(
                                        "MAPPED {} -> {}",
                                        learn.label(),
                                        midi_note_name(d1)
                                    );
                                    st.learn_target = None;
                                    return;
                                }
                            }
                            (tgt, 0xB0) if !matches!(tgt, MidiBindTarget::DrumPad(_)) => {
                                st.config.bind_cc(tgt, d1);
                                st.config.save();
                                st.last_msg = format!("MAPPED {} -> CC {}", tgt.label(), d1);
                                st.learn_target = None;
                                return;
                            }
                            _ => {}
                        }
                    }

                    match kind {
                        0x90 if d2 > 0 => {
                            st.last_msg = format!("CH{} NOTE {} VEL {}", ch, midi_note_name(d1), d2);
                            if !st.config.track_enabled {
                                return;
                            }
                            let pad_idx = st.config.drum_pad_notes.iter().position(|&n| n == d1);
                            let transposed = (d1 as i16 + st.config.transpose as i16).clamp(0, 127) as u8;
                            let routing = st.config.routing;
                            let _ = st.tx.push(MidiRtEvent::NoteOn {
                                note: transposed,
                                vel: d2,
                                routing,
                                pad_idx,
                            });
                        }
                        0x80 | 0x90 => {
                            if !st.config.track_enabled {
                                return;
                            }
                            let transposed = (d1 as i16 + st.config.transpose as i16).clamp(0, 127) as u8;
                            let _ = st.tx.push(MidiRtEvent::NoteOff { note: transposed });
                        }
                        0xB0 => {
                            st.last_msg = format!("CH{} CC {} VAL {}", ch, d1, d2);
                            if d1 == 64 && st.config.track_enabled {
                                let _ = st.tx.push(MidiRtEvent::Sustain { down: d2 >= 64 });
                            }
                            if st.config.remote_enabled {
                                if let Some(m) = st.config.cc_mappings.iter().find(|m| m.cc == d1).copied() {
                                    let norm = (d2 as f32) / 127.0;
                                    let _ = st.tx.push(MidiRtEvent::Control {
                                        target: m.target,
                                        value_norm: norm,
                                        pressed: d2 >= 64,
                                    });
                                }
                            }
                        }
                        _ => {}
                    }
                },
                (),
            )
            .map_err(|e| format!("MIDI CONNECT ERR: {}", e))?;

        self._conn = Some(conn);
        self.connected_port = Some(port_name.to_string());
        self.update_config(|c| c.selected_port = port_name.to_string());
        Ok(())
    }
}
