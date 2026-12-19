use crate::presets::{PedalSlot, TrackRole, AMP_PRESETS};
use crate::types::{ChordQuality, SynthEngine, TrackFxSettings, TransportCmd, UiTelemetry, MAX_TRACKS};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

// ============================================================================
// Pure-Rust ISO/IEC 18004 QR Code Generator (Versions 2, 3, 4 - ECC Level L)
// ============================================================================

#[derive(Clone)]
pub struct QrMatrix {
    pub size: usize,
    pub modules: Vec<bool>, // row-major: modules[r * size + c] == true => dark
}

impl QrMatrix {
    pub fn get(&self, r: usize, c: usize) -> bool {
        self.modules[r * self.size + c]
    }
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut res = 0u8;
    for _ in 0..8 {
        if (b & 1) != 0 {
            res ^= a;
        }
        let hi = (a & 0x80) != 0;
        a <<= 1;
        if hi {
            a ^= 0x1D;
        }
        b >>= 1;
    }
    res
}

fn rs_generator(degree: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    let mut root = 1u8;
    for _ in 0..degree {
        let mut next = vec![0u8; poly.len() + 1];
        for (i, &c) in poly.iter().enumerate() {
            next[i] ^= c;
            next[i + 1] ^= gf_mul(c, root);
        }
        poly = next;
        root = gf_mul(root, 2);
    }
    poly
}

fn rs_remainder(data: &[u8], ec_len: usize) -> Vec<u8> {
    let poly = rs_generator(ec_len);
    let mut rem = vec![0u8; ec_len];
    for &b in data {
        let factor = b ^ rem[0];
        rem.rotate_left(1);
        rem[ec_len - 1] = 0;
        for i in 0..ec_len {
            rem[i] ^= gf_mul(poly[i + 1], factor);
        }
    }
    rem
}

fn format_info_ecc_l(mask: u8) -> u16 {
    // ECC level L = 0b01
    let data = ((0b01u16) << 3) | ((mask as u16) & 0x07);
    let mut rem = data << 10;
    for i in (0..5).rev() {
        if (rem & (1 << (i + 10))) != 0 {
            rem ^= 0x537 << i;
        }
    }
    ((data << 10) | rem) ^ 0x5412
}

pub fn encode_qr(text: &str) -> QrMatrix {
    let bytes = text.as_bytes();
    // Pick smallest single-block ECC-L version that fits (V2: 32B, V3: 53B, V4: 78B)
    let (version, size, data_cw, ec_cw) = if bytes.len() <= 32 {
        (2usize, 25usize, 34usize, 10usize)
    } else if bytes.len() <= 53 {
        (3usize, 29usize, 55usize, 15usize)
    } else {
        (4usize, 33usize, 80usize, 20usize)
    };
    let payload = &bytes[..bytes.len().min(data_cw.saturating_sub(2))];

    // Build bit stream: Byte mode (0100) + 8-bit length + payload + terminator + padding
    let mut bits: Vec<bool> = Vec::with_capacity(data_cw * 8);
    let push_bits = |v: &mut Vec<bool>, val: u32, len: usize| {
        for i in (0..len).rev() {
            v.push(((val >> i) & 1) != 0);
        }
    };
    push_bits(&mut bits, 0b0100, 4);
    push_bits(&mut bits, payload.len() as u32, 8);
    for &b in payload {
        push_bits(&mut bits, b as u32, 8);
    }
    let term = (data_cw * 8).saturating_sub(bits.len()).min(4);
    push_bits(&mut bits, 0, term);
    while bits.len() % 8 != 0 {
        bits.push(false);
    }
    let mut codewords: Vec<u8> = Vec::with_capacity(data_cw + ec_cw);
    for chunk in bits.chunks(8) {
        let mut b = 0u8;
        for &bit in chunk {
            b = (b << 1) | if bit { 1 } else { 0 };
        }
        codewords.push(b);
    }
    let pad_bytes = [0xECu8, 0x11u8];
    let mut pi = 0;
    while codewords.len() < data_cw {
        codewords.push(pad_bytes[pi & 1]);
        pi += 1;
    }
    let ec = rs_remainder(&codewords, ec_cw);
    codewords.extend_from_slice(&ec);

    // Initialize matrix and function-pattern mask
    let mut grid = vec![false; size * size];
    let mut is_func = vec![false; size * size];

    let set_fn = |grid: &mut [bool], is_func: &mut [bool], r: isize, c: isize, dark: bool| {
        if r >= 0 && c >= 0 && (r as usize) < size && (c as usize) < size {
            let idx = (r as usize) * size + (c as usize);
            grid[idx] = dark;
            is_func[idx] = true;
        }
    };

    // 3 Finder patterns + separators
    for &(fr, fc) in &[(0isize, 0isize), (0, size as isize - 7), (size as isize - 7, 0)] {
        for dr in -1..=7 {
            for dc in -1..=7 {
                let in_box = dr >= 0 && dr <= 6 && dc >= 0 && dc <= 6;
                let dark = in_box
                    && (dr == 0
                        || dr == 6
                        || dc == 0
                        || dc == 6
                        || (dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4));
                set_fn(&mut grid, &mut is_func, fr + dr, fc + dc, dark);
            }
        }
    }

    // Alignment pattern (all V2, V3, V4 have one alignment pattern at (size-7, size-7))
    let ac = (size - 7) as isize;
    for dr in -2isize..=2 {
        for dc in -2isize..=2 {
            let dark = dr.abs() == 2 || dc.abs() == 2 || (dr == 0 && dc == 0);
            set_fn(&mut grid, &mut is_func, ac + dr, ac + dc, dark);
        }
    }

    // Timing patterns
    for i in 8..(size - 8) {
        let dark = (i % 2) == 0;
        set_fn(&mut grid, &mut is_func, 6, i as isize, dark);
        set_fn(&mut grid, &mut is_func, i as isize, 6, dark);
    }

    // Dark module + reserve format info areas
    set_fn(&mut grid, &mut is_func, (4 * version + 9) as isize, 8, true);
    for i in 0..9 {
        if i != 6 {
            set_fn(&mut grid, &mut is_func, 8, i as isize, false);
            set_fn(&mut grid, &mut is_func, i as isize, 8, false);
        }
    }
    for i in 0..8 {
        set_fn(&mut grid, &mut is_func, 8, (size - 1 - i) as isize, false);
        set_fn(&mut grid, &mut is_func, (size - 1 - i) as isize, 8, false);
    }

    // Place data + EC bits in standard zigzag order
    let mut bit_idx = 0usize;
    let total_bits = codewords.len() * 8;
    let mut col = (size as isize) - 1;
    let mut upward = true;
    while col >= 0 {
        if col == 6 {
            col -= 1;
        }
        for step in 0..size {
            let r = if upward { size - 1 - step } else { step };
            for dx in 0..2 {
                let c = (col - dx) as usize;
                let idx = r * size + c;
                if !is_func[idx] {
                    let bit = if bit_idx < total_bits {
                        ((codewords[bit_idx >> 3] >> (7 - (bit_idx & 7))) & 1) != 0
                    } else {
                        false
                    };
                    grid[idx] = bit;
                    bit_idx += 1;
                }
            }
        }
        upward = !upward;
        col -= 2;
    }

    // Apply Mask 0 ((r + c) % 2 == 0) to data modules and write format bits
    let mask_id = 0u8;
    for r in 0..size {
        for c in 0..size {
            let idx = r * size + c;
            if !is_func[idx] && ((r + c) % 2 == 0) {
                grid[idx] = !grid[idx];
            }
        }
    }

    let fmt = format_info_ecc_l(mask_id);
    let fmt_bit = |k: usize| -> bool { ((fmt >> k) & 1) != 0 };
    // First copy around top-left finder
    let tl_coords: [(usize, usize); 15] = [
        (8, 0), (8, 1), (8, 2), (8, 3), (8, 4), (8, 5), (8, 7), (8, 8),
        (7, 8), (5, 8), (4, 8), (3, 8), (2, 8), (1, 8), (0, 8),
    ];
    for (i, &(r, c)) in tl_coords.iter().enumerate() {
        grid[r * size + c] = fmt_bit(14 - i);
    }
    // Second copy split between bottom-left and top-right finders
    for i in 0..7 {
        grid[(size - 1 - i) * size + 8] = fmt_bit(14 - i);
    }
    for i in 0..8 {
        grid[8 * size + (size - 8 + i)] = fmt_bit(7 - i);
    }

    QrMatrix { size, modules: grid }
}

// ============================================================================
// LAN IP Detection & Shared Bridge State
// ============================================================================

pub fn detect_lan_ip() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !ip.starts_with("127.") && ip != "0.0.0.0" {
                    return ip;
                }
            }
        }
    }
    "127.0.0.1".to_string()
}

struct SharedRemoteState {
    telemetry: UiTelemetry,
    theme_mode: u8,
    synth_sustain: bool,
    token: String,
    last_client_seen: Option<Instant>,
    client_hits: u64,
}

impl Default for SharedRemoteState {
    fn default() -> Self {
        Self {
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
                track_fx: [TrackFxSettings::default(); MAX_TRACKS],
                track_roles: [TrackRole::Standard; MAX_TRACKS],
                track_amp_presets: [0; MAX_TRACKS],
                track_vocal_presets: [0; MAX_TRACKS],
                track_auto: std::array::from_fn(|_| Default::default()).into(),
                master_auto: Default::default(),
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
                drum_kit_mode: crate::drums::DrumKitMode::Lofi,
                drum_slot_presets: [crate::drums::DrumPreset::IndieRock; crate::drums::DRUM_BANKS],
                drum_patterns: [[[0; crate::drums::DRUM_STEPS]; crate::drums::DRUM_VOICES]; crate::drums::DRUM_BANKS],
                drum_clips: Vec::new().into(),
                audio_clips: Vec::new().into(),
                midi_clips: Vec::new().into(),
                midi_audition: false,
                midi_audition_clip_id: None,
                midi_audition_step: None,
                last_created_midi_clip_id: None,
                track_names: crate::types::default_track_names().into(),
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
                peaks: [[0.0; crate::types::WAVEFORM_BINS]; MAX_TRACKS],
                status_banner: None,
                synth_sync_gen: 1,
                synth_engine: crate::types::SynthEngine::Omnichord,
                track_synth_engine: [crate::types::SynthEngine::Omnichord; MAX_TRACKS],
                track_synth_preset: [0; MAX_TRACKS],
                track_synth_params: [crate::types::SynthEngine::Omnichord.default_params(); MAX_TRACKS],
            },
            theme_mode: 0,
            synth_sustain: false,
            token: generate_session_token(),
            last_client_seen: None,
            client_hits: 0,
        }
    }
}

fn generate_session_token() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    let mut x = nanos ^ ((std::process::id() as u64) << 32) ^ 0xA076_1D64_78BD_642F;
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    format!("{:010X}", x & 0x00FF_FFFF_FFFF)
}

pub struct RemoteServer {
    running: Arc<AtomicBool>,
    state: Arc<Mutex<SharedRemoteState>>,
    cmd_rx: mpsc::Receiver<TransportCmd>,
    cmd_tx: mpsc::Sender<TransportCmd>,
    pub url: String,
    pub port: u16,
    pub qr: QrMatrix,
    pub last_error: Option<String>,
    req_counter: Arc<AtomicU64>,
}

impl RemoteServer {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let ip = detect_lan_ip();
        let state = Arc::new(Mutex::new(SharedRemoteState::default()));
        let tok = state.lock().map(|s| s.token.clone()).unwrap_or_default();
        let url = format!("http://{}:7480/?k={}", ip, tok);
        let qr = encode_qr(&url);
        Self {
            running: Arc::new(AtomicBool::new(false)),
            state,
            cmd_rx,
            cmd_tx,
            url,
            port: 7480,
            qr,
            last_error: None,
            req_counter: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn rotate_token(&mut self) {
        let new_tok = generate_session_token();
        if let Ok(mut st) = self.state.lock() {
            st.token = new_tok.clone();
            st.last_client_seen = None;
        }
        let ip = detect_lan_ip();
        self.url = format!("http://{}:{}/?k={}", ip, self.port, new_tok);
        self.qr = encode_qr(&self.url);
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn has_recent_client(&self) -> bool {
        if let Ok(st) = self.state.lock() {
            if let Some(t) = st.last_client_seen {
                return t.elapsed() < Duration::from_secs(5);
            }
        }
        false
    }

    pub fn start(&mut self) {
        if self.is_running() {
            return;
        }
        let listener = TcpListener::bind("0.0.0.0:7480")
            .or_else(|_| TcpListener::bind("0.0.0.0:0"));
        let listener = match listener {
            Ok(l) => l,
            Err(e) => {
                self.last_error = Some(format!("BIND ERROR: {}", e));
                return;
            }
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(7480);
        let _ = listener.set_nonblocking(true);

        let ip = detect_lan_ip();
        self.port = port;
        let tok = generate_session_token();
        if let Ok(mut st) = self.state.lock() {
            st.token = tok.clone();
            st.last_client_seen = None;
        }
        self.url = format!("http://{}:{}/?k={}", ip, port, tok);
        self.qr = encode_qr(&self.url);
        self.last_error = None;
        self.running.store(true, Ordering::Relaxed);

        let running = self.running.clone();
        let state = self.state.clone();
        let cmd_tx = self.cmd_tx.clone();
        let req_counter = self.req_counter.clone();

        std::thread::spawn(move || {
            while running.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _addr)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_nodelay(true);
                        let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
                        let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
                        req_counter.fetch_add(1, Ordering::Relaxed);
                        handle_http_client(stream, &state, &cmd_tx);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(12));
                    }
                    Err(_) => {
                        std::thread::sleep(Duration::from_millis(30));
                    }
                }
            }
        });
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Ok(mut st) = self.state.lock() {
            st.last_client_seen = None;
        }
    }

    pub fn update_telemetry(&self, telemetry: &UiTelemetry, theme_mode: u8) {
        if !self.is_running() {
            return;
        }
        if let Ok(mut st) = self.state.try_lock() {
            st.telemetry = telemetry.clone();
            st.theme_mode = theme_mode;
        }
    }

    pub fn poll_commands(&self) -> Vec<TransportCmd> {
        let mut out = Vec::new();
        while let Ok(cmd) = self.cmd_rx.try_recv() {
            out.push(cmd);
        }
        out
    }
}

impl Drop for RemoteServer {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
    }
}

// ============================================================================
// HTTP Request Handler + Zero-Dependency JSON State / Command Parser
// ============================================================================

fn extract_req_token(req: &str, path: &str) -> String {
    for line in req.lines().skip(1) {
        if line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("x-fihh-token") {
                return v.trim().to_string();
            }
        }
    }
    if let Some((_, qs)) = path.split_once('?') {
        for pair in qs.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k.trim() == "k" {
                    return v.trim().to_string();
                }
            }
        }
    }
    String::new()
}

fn ct_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() || ab.is_empty() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn handle_http_client(
    mut stream: TcpStream,
    state: &Arc<Mutex<SharedRemoteState>>,
    cmd_tx: &mpsc::Sender<TransportCmd>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/");

    if method == "OPTIONS" {
        let _ = write_http_response(&mut stream, "204 No Content", "text/plain", b"");
        return;
    }

    let req_tok = extract_req_token(&req, path);
    let expected_tok = state.lock().map(|s| s.token.clone()).unwrap_or_default();
    let authed = ct_eq(&req_tok, &expected_tok);

    if method == "GET" && (path == "/" || path.starts_with("/?")) {
        if !authed {
            let _ = write_http_response(
                &mut stream,
                "401 Unauthorized",
                "text/html; charset=utf-8",
                b"<!DOCTYPE html><html><body style='background:#12141a;color:#ecf0f6;font-family:monospace;display:flex;height:100vh;align-items:center;justify-content:center;text-align:center'><div><h2>FIHHLAB REMOTE</h2><p>SESSION EXPIRED OR INVALID QR.<br>SCAN THE CURRENT QR CODE ON YOUR PC.</p></div></body></html>",
            );
            return;
        }
        if let Ok(mut st) = state.lock() {
            st.last_client_seen = Some(Instant::now());
            st.client_hits = st.client_hits.saturating_add(1);
        }
        let _ = write_http_response(&mut stream, "200 OK", "text/html; charset=utf-8", MOBILE_HTML.as_bytes());
        return;
    }

    if !authed {
        let _ = write_http_response(&mut stream, "401 Unauthorized", "application/json", b"{\"err\":\"auth\"}");
        return;
    }

    if method == "GET" && path.starts_with("/api/presets") {
        let json = serialize_presets_catalog_json();
        let _ = write_http_response(&mut stream, "200 OK", "application/json", json.as_bytes());
        return;
    }

    if method == "GET" && path.starts_with("/api/state") {
        let json = if let Ok(mut st) = state.lock() {
            st.last_client_seen = Some(Instant::now());
            serialize_state_json(&st.telemetry, st.theme_mode, st.synth_sustain)
        } else {
            "{}".to_string()
        };
        let _ = write_http_response(&mut stream, "200 OK", "application/json", json.as_bytes());
        return;
    }

    if method == "POST" && path.starts_with("/api/cmd") {
        let body = req.split("\r\n\r\n").nth(1).unwrap_or("").trim();
        let ok = apply_remote_command(body, state, cmd_tx);
        let resp: &[u8] = if ok { b"{\"ok\":true}" } else { b"{\"ok\":false}" };
        let _ = write_http_response(&mut stream, "200 OK", "application/json", resp);
        return;
    }

    let _ = write_http_response(&mut stream, "404 Not Found", "text/plain", b"Not Found");
}

fn serialize_presets_catalog_json() -> String {
    let mut s = String::with_capacity(8192);
    s.push_str("{\"amps\":[");
    for (i, ap) in AMP_PRESETS.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"i\":{},\"c\":\"{}\",\"n\":\"{}\"}}",
            i,
            json_escape(ap.category),
            json_escape(ap.name)
        ));
    }
    s.push_str("],\"synths\":[");
    for (ei, &eng) in SynthEngine::ALL.iter().enumerate() {
        if ei > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"i\":{},\"n\":\"{}\",\"c\":\"{}\",\"p\":[",
            ei,
            json_escape(eng.label()),
            json_escape(eng.category().label())
        ));
        for (pi, pr) in eng.presets().iter().enumerate() {
            if pi > 0 {
                s.push(',');
            }
            s.push('"');
            s.push_str(&json_escape(pr.name));
            s.push('"');
        }
        s.push_str("]}");
    }
    s.push_str("]}");
    s
}

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

fn pedal_slot_id(slot: PedalSlot) -> &'static str {
    match slot {
        PedalSlot::Comp => "comp",
        PedalSlot::Klon => "klon",
        PedalSlot::Overdrive => "od",
        PedalSlot::Rat => "rat",
        PedalSlot::Distortion => "dist",
        PedalSlot::Fuzz => "fuzz",
        PedalSlot::FuzzFace => "ff",
        PedalSlot::Phaser => "phaser",
        PedalSlot::AmpHead => "amp",
        PedalSlot::Flanger => "flanger",
        PedalSlot::Chorus => "chorus",
        PedalSlot::Tremolo => "trem",
        PedalSlot::Delay => "delay",
        PedalSlot::SurfyBear => "surfy",
        PedalSlot::Reverb => "reverb",
        PedalSlot::Pitch => "pitch",
    }
}

fn serialize_state_json(t: &UiTelemetry, theme_mode: u8, synth_sustain: bool) -> String {
    let tc = t.track_count.clamp(1, MAX_TRACKS);
    let mut s = String::with_capacity(8192);
    s.push('{');
    s.push_str(&format!(
        "\"theme\":{},\"tc\":{},\"play\":{},\"rec\":{},\"mon\":{},\"mtr\":{},\"loop\":{},\"bpm\":{:.1},\"active\":{},\"armed\":{},\"m_peak\":{:.3},\"ml\":{:.3},\"mr\":{:.3},\"m_gain\":{:.3},\"m_drive\":{:.3},\"m_speed\":{:.3},\"m_tape\":{},\"amp_preset_count\":{},",
        theme_mode,
        tc,
        t.is_playing,
        t.is_recording,
        t.monitor_enabled,
        t.metro_enabled,
        t.loop_enabled,
        t.bpm,
        t.active_track,
        t.armed_track.map(|a| a as i32).unwrap_or(-1),
        t.master_peak.clamp(0.0, 1.5),
        t.master_peak_l.clamp(0.0, 1.5),
        t.master_peak_r.clamp(0.0, 1.5),
        t.master_gain,
        t.master_drive,
        t.master_speed,
        t.master_tape_enabled,
        AMP_PRESETS.len(),
    ));
    s.push_str("\"tracks\":[");
    for i in 0..tc {
        if i > 0 {
            s.push(',');
        }
        let fx = &t.track_fx[i];
        let role_str = match t.track_roles[i] {
            TrackRole::Standard => "STD",
            TrackRole::Instrument => "INST",
            TrackRole::Vocal => "VOX",
            TrackRole::Midi => "MIDI",
        };
        let amp_idx = (t.track_amp_presets[i] as usize).min(AMP_PRESETS.len().saturating_sub(1));
        let amp_preset_name = json_escape(AMP_PRESETS[amp_idx].name);
        let s_eng = t.track_synth_engine[i];
        let s_presets = s_eng.presets();
        let s_pidx = (t.track_synth_preset[i] as usize).min(s_presets.len().saturating_sub(1));
        let s_pname = json_escape(s_presets.get(s_pidx).map(|p| p.name).unwrap_or("DEFAULT"));
        let s_par = t.track_synth_params[i];
        let pb = &fx.amp.pedals;
        let is_op1 = s_eng == crate::types::SynthEngine::Op1Synth;
        let has_mod = s_eng.uses_modulation();
        s.push_str(&format!(
            "{{\"i\":{},\"role\":\"{}\",\"vol\":{:.3},\"pan\":{:.3},\"m\":{},\"s\":{},\"pk\":{:.3},\"pl\":{:.3},\"pr\":{:.3},\"eq\":[{:.2},{:.2},{:.2}],\"dly\":[{},{:.3},{:.3}],\"rev\":[{},{:.3},{:.3}],\"chr\":[{},{:.3},{:.3}],\"chp\":[{},{:.3},{:.3}],\"syn\":{{\"eng\":{},\"ename\":\"{}\",\"strum\":{},\"op1\":{},\"has_mod\":{},\"mono\":{},\"pidx\":{},\"pname\":\"{}\",\"vol\":{:.2},\"col\":{:.2},\"rel\":{:.5},\"sus\":{}}},\"amp\":{{\"on\":{},\"mute\":{},\"pidx\":{},\"pname\":\"{}\",\"g\":{:.3},\"b\":{:.3},\"m\":{:.3},\"t\":{:.3},\"p\":{:.3},\"mv\":{:.3},\"chain\":[",
            i,
            role_str,
            fx.volume,
            t.pans[i],
            t.muted[i],
            t.soloed[i],
            t.track_peaks[i].clamp(0.0, 1.5),
            t.track_peaks_l[i].clamp(0.0, 1.5),
            t.track_peaks_r[i].clamp(0.0, 1.5),
            fx.eq_low,
            fx.eq_mid,
            fx.eq_high,
            fx.delay_enabled,
            fx.delay_mix,
            fx.delay_fb,
            fx.reverb_enabled,
            fx.reverb_mix,
            fx.reverb_decay,
            fx.chorus_enabled,
            fx.chorus_mix,
            fx.chorus_depth,
            fx.chip_enabled,
            fx.chip_mix,
            fx.chip_crush,
            s_eng as usize,
            json_escape(s_eng.label()),
            s_eng.uses_strumplate(),
            is_op1,
            has_mod,
            s_par.mono_mode,
            s_pidx,
            s_pname,
            s_par.volume,
            s_par.color,
            s_par.release_speed,
            synth_sustain,
            fx.amp.enabled,
            fx.amp.tuner_mute,
            amp_idx,
            amp_preset_name,
            fx.amp.gain,
            fx.amp.bass,
            fx.amp.mid,
            fx.amp.treble,
            fx.amp.presence,
            fx.amp.master,
        ));
        let chain = pb.active_slice();
        for (ci, &slot) in chain.iter().enumerate() {
            if ci > 0 {
                s.push(',');
            }
            s.push('"');
            s.push_str(pedal_slot_id(slot));
            s.push('"');
        }
        s.push_str(&format!(
            "],\"pedals\":{{\"pitch\":[{},{:.2},{:.2},{:.2}],\"comp\":[{},{:.2},{:.2},{:.2}],\"klon\":[{},{:.2},{:.2},{:.2}],\"od\":[{},{:.2},{:.2},{:.2}],\"rat\":[{},{:.2},{:.2},{:.2}],\"dist\":[{},{:.2},{:.2},{:.2}],\"fuzz\":[{},{:.2},{:.2},{:.2}],\"ff\":[{},{:.2},{:.2},{:.2}],\"phaser\":[{},{:.2},{:.2},{:.2}],\"flanger\":[{},{:.2},{:.2},{:.2}],\"chorus\":[{},{:.2},{:.2},{:.2}],\"trem\":[{},{:.2},{:.2},{:.2}],\"delay\":[{},{:.2},{:.2},{:.2}],\"surfy\":[{},{:.2},{:.2},{:.2}],\"reverb\":[{},{:.2},{:.2},{:.2}]}}}}}}",
            pb.pitch_on, pb.pitch_shift, pb.pitch_tone, pb.pitch_mix,
            pb.comp_on, pb.comp_sens, pb.comp_attack, pb.comp_level,
            pb.klon_on, pb.klon_gain, pb.klon_treble, pb.klon_out,
            pb.od_on, pb.od_drive, pb.od_tone, pb.od_level,
            pb.rat_on, pb.rat_dist, pb.rat_filter, pb.rat_vol,
            pb.dist_on, pb.dist_gain, pb.dist_tone, pb.dist_level,
            pb.fuzz_on, pb.fuzz_sustain, pb.fuzz_tone, pb.fuzz_level,
            pb.ff_on, pb.ff_vol, pb.ff_fuzz, pb.ff_bias,
            pb.phaser_on, pb.phaser_rate, pb.phaser_depth, pb.phaser_fb,
            pb.flanger_on, pb.flanger_man, pb.flanger_rate, pb.flanger_res,
            pb.chorus_on, pb.chorus_rate, pb.chorus_depth, pb.chorus_mix,
            pb.trem_on, pb.trem_rate, pb.trem_depth, pb.trem_wave,
            pb.delay_on, pb.delay_time, pb.delay_fb, pb.delay_mix,
            pb.surfy_on, pb.surfy_dwell, pb.surfy_tone, pb.surfy_mix,
            pb.reverb_on, pb.reverb_decay, pb.reverb_tone, pb.reverb_mix,
        ));
    }
    s.push_str("]}");
    s
}

/// Parses URL-encoded key=value pairs (`cmd=vol&t=0&v=0.85`) for ultra-simple, zero-crate reliability.
fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a << 4) | b) as u8);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn apply_remote_command(
    body: &str,
    state: &Arc<Mutex<SharedRemoteState>>,
    cmd_tx: &mpsc::Sender<TransportCmd>,
) -> bool {
    let mut cmd = "";
    let mut t: usize = 0;
    let mut v: f32 = 0.0;
    let mut p_raw = "";
    let mut k: usize = 0;

    for pair in body.split('&') {
        if let Some((key, val)) = pair.split_once('=') {
            match key.trim() {
                "cmd" => cmd = val.trim(),
                "t" => t = val.trim().parse().unwrap_or(0),
                "v" => v = val.trim().parse().unwrap_or(0.0),
                "p" => p_raw = val.trim(),
                "k" => k = val.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    let p_decoded = url_decode(p_raw);
    let p = p_decoded.as_str();

    let mut st = match state.lock() {
        Ok(g) => g,
        Err(_) => return false,
    };
    st.last_client_seen = Some(Instant::now());
    let tc = st.telemetry.track_count.clamp(1, MAX_TRACKS);
    let safe_t = t.min(tc - 1);

    match cmd {
        "play" => {
            if st.telemetry.is_playing {
                let _ = cmd_tx.send(TransportCmd::Stop);
            } else {
                let _ = cmd_tx.send(TransportCmd::Play);
            }
        }
        "stop" => {
            let _ = cmd_tx.send(TransportCmd::Stop);
        }
        "rec" => {
            let _ = cmd_tx.send(TransportCmd::RecordToggle);
        }
        "rew" => {
            let _ = cmd_tx.send(TransportCmd::Rewind);
        }
        "mon" => {
            let _ = cmd_tx.send(TransportCmd::ToggleMonitor);
        }
        "mtr" => {
            let _ = cmd_tx.send(TransportCmd::ToggleMetronome);
        }
        "loop" => {
            let _ = cmd_tx.send(TransportCmd::ToggleLoop);
        }
        "bpm" => {
            let _ = cmd_tx.send(TransportCmd::SetBpm(v.clamp(40.0, 240.0)));
        }
        "select" => {
            let _ = cmd_tx.send(TransportCmd::SelectTrack(safe_t));
        }
        "mute" => {
            st.telemetry.muted[safe_t] = !st.telemetry.muted[safe_t];
            let _ = cmd_tx.send(TransportCmd::ToggleMute(safe_t));
        }
        "solo" => {
            st.telemetry.soloed[safe_t] = !st.telemetry.soloed[safe_t];
            let _ = cmd_tx.send(TransportCmd::ToggleSolo(safe_t));
        }
        "arm" => {
            let _ = cmd_tx.send(TransportCmd::ToggleArm(safe_t));
        }
        "pan" => {
            let pv = v.clamp(-1.0, 1.0);
            st.telemetry.pans[safe_t] = pv;
            let _ = cmd_tx.send(TransportCmd::SetTrackPan(safe_t, pv));
        }
        "vol" => {
            let mut fx = st.telemetry.track_fx[safe_t];
            fx.volume = v.clamp(0.0, 1.6);
            st.telemetry.track_fx[safe_t] = fx;
            let _ = cmd_tx.send(TransportCmd::SetTrackFx(safe_t, fx));
        }
        "m_gain" => {
            let mg = v.clamp(0.0, 2.0);
            st.telemetry.master_gain = mg;
            let _ = cmd_tx.send(TransportCmd::SetMasterGain(mg));
        }
        "m_drive" => {
            let md = v.clamp(0.5, 3.5);
            st.telemetry.master_drive = md;
            let _ = cmd_tx.send(TransportCmd::SetMasterDrive(md));
        }
        "m_speed" => {
            let ms = v.clamp(0.5, 1.5);
            st.telemetry.master_speed = ms;
            let _ = cmd_tx.send(TransportCmd::SetMasterSpeed(ms));
        }
        "m_tape" => {
            st.telemetry.master_tape_enabled = !st.telemetry.master_tape_enabled;
            let _ = cmd_tx.send(TransportCmd::ToggleMasterTape);
        }
        "fx" => {
            let mut fx = st.telemetry.track_fx[safe_t];
            match p {
                "eq_l" => fx.eq_low = v.clamp(-12.0, 12.0),
                "eq_m" => fx.eq_mid = v.clamp(-12.0, 12.0),
                "eq_h" => fx.eq_high = v.clamp(-12.0, 12.0),
                "dly_on" => fx.delay_enabled = !fx.delay_enabled,
                "dly_mix" => fx.delay_mix = v.clamp(0.0, 1.0),
                "dly_fb" => fx.delay_fb = v.clamp(0.0, 0.92),
                "rev_on" => fx.reverb_enabled = !fx.reverb_enabled,
                "rev_mix" => fx.reverb_mix = v.clamp(0.0, 1.0),
                "rev_dec" => fx.reverb_decay = v.clamp(0.05, 0.95),
                "chr_on" => fx.chorus_enabled = !fx.chorus_enabled,
                "chr_mix" => fx.chorus_mix = v.clamp(0.0, 1.0),
                "chr_dep" => fx.chorus_depth = v.clamp(0.0, 1.0),
                "chp_on" => fx.chip_enabled = !fx.chip_enabled,
                "chp_mix" => fx.chip_mix = v.clamp(0.0, 1.0),
                "chp_cr" => fx.chip_crush = v.clamp(0.0, 1.0),
                _ => return false,
            }
            st.telemetry.track_fx[safe_t] = fx;
            let _ = cmd_tx.send(TransportCmd::SetTrackFx(safe_t, fx));
        }
        "amp" => {
            let mut fx = st.telemetry.track_fx[safe_t];
            match p {
                "on" => fx.amp.enabled = !fx.amp.enabled,
                "mute" => fx.amp.tuner_mute = !fx.amp.tuner_mute,
                "g" => fx.amp.gain = v.clamp(0.0, 1.0),
                "b" => fx.amp.bass = v.clamp(0.0, 1.0),
                "m" => fx.amp.mid = v.clamp(0.0, 1.0),
                "t" => fx.amp.treble = v.clamp(0.0, 1.0),
                "p" => fx.amp.presence = v.clamp(0.0, 1.0),
                "mv" => fx.amp.master = v.clamp(0.0, 1.5),
                "preset_step" => {
                    let total = AMP_PRESETS.len();
                    let cur = st.telemetry.track_amp_presets[safe_t] as usize;
                    let next = if v < 0.0 {
                        if cur == 0 { total - 1 } else { cur - 1 }
                    } else {
                        (cur + 1) % total
                    };
                    AMP_PRESETS[next].apply_to(&mut fx);
                    fx.amp.enabled = true;
                    st.telemetry.track_amp_presets[safe_t] = next as u8;
                    st.telemetry.track_fx[safe_t] = fx;
                    let _ = cmd_tx.send(TransportCmd::SetTrackRole(safe_t, TrackRole::Instrument));
                    let _ = cmd_tx.send(TransportCmd::SetTrackPresetIdx {
                        track: safe_t,
                        is_amp: true,
                        idx: next as u8,
                    });
                    let _ = cmd_tx.send(TransportCmd::SetTrackFx(safe_t, fx));
                    return true;
                }
                "preset_set" => {
                    let idx = (v.round() as usize).min(AMP_PRESETS.len().saturating_sub(1));
                    AMP_PRESETS[idx].apply_to(&mut fx);
                    fx.amp.enabled = true;
                    st.telemetry.track_amp_presets[safe_t] = idx as u8;
                    st.telemetry.track_fx[safe_t] = fx;
                    let _ = cmd_tx.send(TransportCmd::SetTrackRole(safe_t, TrackRole::Instrument));
                    let _ = cmd_tx.send(TransportCmd::SetTrackPresetIdx {
                        track: safe_t,
                        is_amp: true,
                        idx: idx as u8,
                    });
                    let _ = cmd_tx.send(TransportCmd::SetTrackFx(safe_t, fx));
                    return true;
                }
                _ => return false,
            }
            st.telemetry.track_fx[safe_t] = fx;
            let _ = cmd_tx.send(TransportCmd::SetTrackFx(safe_t, fx));
        }
        "set_role_inst" => {
            st.telemetry.track_roles[safe_t] = TrackRole::Instrument;
            let _ = cmd_tx.send(TransportCmd::SetTrackRole(safe_t, TrackRole::Instrument));
        }
        "pedal_swap" => {
            let mut fx = st.telemetry.track_fx[safe_t];
            let len = fx.amp.pedals.chain_len.clamp(1, PedalSlot::MAX_SLOTS);
            let a = k;
            let b = v.round() as usize;
            if a < len && b < len && a != b {
                fx.amp.pedals.chain.swap(a, b);
                st.telemetry.track_fx[safe_t] = fx;
                let _ = cmd_tx.send(TransportCmd::SetTrackFx(safe_t, fx));
            }
        }
        "pedal_toggle" => {
            let mut fx = st.telemetry.track_fx[safe_t];
            let pb = &mut fx.amp.pedals;
            match p {
                "pitch" => pb.pitch_on = !pb.pitch_on,
                "comp" => pb.comp_on = !pb.comp_on,
                "klon" => pb.klon_on = !pb.klon_on,
                "od" => pb.od_on = !pb.od_on,
                "rat" => pb.rat_on = !pb.rat_on,
                "dist" => pb.dist_on = !pb.dist_on,
                "fuzz" => pb.fuzz_on = !pb.fuzz_on,
                "ff" => pb.ff_on = !pb.ff_on,
                "phaser" => pb.phaser_on = !pb.phaser_on,
                "flanger" => pb.flanger_on = !pb.flanger_on,
                "chorus" => pb.chorus_on = !pb.chorus_on,
                "trem" => pb.trem_on = !pb.trem_on,
                "delay" => pb.delay_on = !pb.delay_on,
                "surfy" => pb.surfy_on = !pb.surfy_on,
                "reverb" => pb.reverb_on = !pb.reverb_on,
                _ => return false,
            }
            fx.amp.enabled = true;
            st.telemetry.track_fx[safe_t] = fx;
            let _ = cmd_tx.send(TransportCmd::SetTrackFx(safe_t, fx));
        }
        "pedal_knob" => {
            let mut fx = st.telemetry.track_fx[safe_t];
            let pb = &mut fx.amp.pedals;
            let val = v.clamp(0.0, 1.0);
            match (p, k) {
                ("pitch", 0) => pb.pitch_shift = val,
                ("pitch", 1) => pb.pitch_tone = val,
                ("pitch", 2) => pb.pitch_mix = val,
                ("comp", 0) => pb.comp_sens = val,
                ("comp", 1) => pb.comp_attack = val,
                ("comp", 2) => pb.comp_level = val,
                ("klon", 0) => pb.klon_gain = val,
                ("klon", 1) => pb.klon_treble = val,
                ("klon", 2) => pb.klon_out = val,
                ("od", 0) => pb.od_drive = val,
                ("od", 1) => pb.od_tone = val,
                ("od", 2) => pb.od_level = val,
                ("rat", 0) => pb.rat_dist = val,
                ("rat", 1) => pb.rat_filter = val,
                ("rat", 2) => pb.rat_vol = val,
                ("dist", 0) => pb.dist_gain = val,
                ("dist", 1) => pb.dist_tone = val,
                ("dist", 2) => pb.dist_level = val,
                ("fuzz", 0) => pb.fuzz_sustain = val,
                ("fuzz", 1) => pb.fuzz_tone = val,
                ("fuzz", 2) => pb.fuzz_level = val,
                ("ff", 0) => pb.ff_vol = val,
                ("ff", 1) => pb.ff_fuzz = val,
                ("ff", 2) => pb.ff_bias = val,
                ("phaser", 0) => pb.phaser_rate = val,
                ("phaser", 1) => pb.phaser_depth = val,
                ("phaser", 2) => pb.phaser_fb = val,
                ("flanger", 0) => pb.flanger_man = val,
                ("flanger", 1) => pb.flanger_rate = val,
                ("flanger", 2) => pb.flanger_res = val,
                ("chorus", 0) => pb.chorus_rate = val,
                ("chorus", 1) => pb.chorus_depth = val,
                ("chorus", 2) => pb.chorus_mix = val,
                ("trem", 0) => pb.trem_rate = val,
                ("trem", 1) => pb.trem_depth = val,
                ("trem", 2) => pb.trem_wave = val,
                ("delay", 0) => pb.delay_time = val,
                ("delay", 1) => pb.delay_fb = val,
                ("delay", 2) => pb.delay_mix = val,
                ("surfy", 0) => pb.surfy_dwell = val,
                ("surfy", 1) => pb.surfy_tone = val,
                ("surfy", 2) => pb.surfy_mix = val,
                ("reverb", 0) => pb.reverb_decay = val,
                ("reverb", 1) => pb.reverb_tone = val,
                ("reverb", 2) => pb.reverb_mix = val,
                _ => return false,
            }
            st.telemetry.track_fx[safe_t] = fx;
            let _ = cmd_tx.send(TransportCmd::SetTrackFx(safe_t, fx));
        }
        "synth_focus" => {
            let focused = v > 0.5;
            let _ = cmd_tx.send(TransportCmd::SelectTrack(safe_t));
            let _ = cmd_tx.send(TransportCmd::SetSynthFocus(focused));
            if focused {
                let _ = cmd_tx.send(TransportCmd::SetDrumsFocus(false));
                let _ = cmd_tx.send(TransportCmd::SetTunerFocus(false));
                let eng = st.telemetry.track_synth_engine[safe_t];
                let pidx = st.telemetry.track_synth_preset[safe_t];
                let par = st.telemetry.track_synth_params[safe_t];
                let _ = cmd_tx.send(TransportCmd::SetTrackSynth {
                    track: safe_t,
                    engine: eng,
                    preset_idx: pidx,
                    params: par,
                });
            }
        }
        "synth_eng" => {
            let cur = st.telemetry.track_synth_engine[safe_t] as usize;
            let total = SynthEngine::ALL.len();
            let next_idx = if v < 0.0 {
                if cur == 0 { total - 1 } else { cur - 1 }
            } else {
                (cur + 1) % total
            };
            let new_eng = SynthEngine::ALL[next_idx];
            let presets = new_eng.presets();
            let new_params = presets.first().map(|pr| pr.params).unwrap_or_else(|| new_eng.default_params());
            st.telemetry.track_synth_engine[safe_t] = new_eng;
            st.telemetry.track_synth_preset[safe_t] = 0;
            st.telemetry.track_synth_params[safe_t] = new_params;
            let _ = cmd_tx.send(TransportCmd::SelectTrack(safe_t));
            let _ = cmd_tx.send(TransportCmd::SetSynthFocus(true));
            let _ = cmd_tx.send(TransportCmd::SetTrackSynth {
                track: safe_t,
                engine: new_eng,
                preset_idx: 0,
                params: new_params,
            });
        }
        "synth_preset" => {
            let eng = st.telemetry.track_synth_engine[safe_t];
            let presets = eng.presets();
            if !presets.is_empty() {
                let cur = (st.telemetry.track_synth_preset[safe_t] as usize).min(presets.len() - 1);
                let next_p = if v < 0.0 {
                    if cur == 0 { presets.len() - 1 } else { cur - 1 }
                } else {
                    (cur + 1) % presets.len()
                };
                let new_params = presets[next_p].params;
                st.telemetry.track_synth_preset[safe_t] = next_p as u8;
                st.telemetry.track_synth_params[safe_t] = new_params;
                let _ = cmd_tx.send(TransportCmd::SelectTrack(safe_t));
                let _ = cmd_tx.send(TransportCmd::SetSynthFocus(true));
                let _ = cmd_tx.send(TransportCmd::SetTrackSynth {
                    track: safe_t,
                    engine: eng,
                    preset_idx: next_p as u8,
                    params: new_params,
                });
            }
        }
        "synth_set_eng" => {
            let idx = (v.round() as usize).min(SynthEngine::ALL.len().saturating_sub(1));
            let new_eng = SynthEngine::ALL[idx];
            let presets = new_eng.presets();
            let new_params = presets.first().map(|pr| pr.params).unwrap_or_else(|| new_eng.default_params());
            st.telemetry.track_synth_engine[safe_t] = new_eng;
            st.telemetry.track_synth_preset[safe_t] = 0;
            st.telemetry.track_synth_params[safe_t] = new_params;
            let _ = cmd_tx.send(TransportCmd::SelectTrack(safe_t));
            let _ = cmd_tx.send(TransportCmd::SetSynthFocus(true));
            let _ = cmd_tx.send(TransportCmd::SetTrackSynth {
                track: safe_t,
                engine: new_eng,
                preset_idx: 0,
                params: new_params,
            });
        }
        "synth_set_preset" => {
            let eng = st.telemetry.track_synth_engine[safe_t];
            let presets = eng.presets();
            if !presets.is_empty() {
                let idx = (v.round() as usize).min(presets.len() - 1);
                let new_params = presets[idx].params;
                st.telemetry.track_synth_preset[safe_t] = idx as u8;
                st.telemetry.track_synth_params[safe_t] = new_params;
                let _ = cmd_tx.send(TransportCmd::SelectTrack(safe_t));
                let _ = cmd_tx.send(TransportCmd::SetSynthFocus(true));
                let _ = cmd_tx.send(TransportCmd::SetTrackSynth {
                    track: safe_t,
                    engine: eng,
                    preset_idx: idx as u8,
                    params: new_params,
                });
            }
        }
        "synth_param" => {
            let eng = st.telemetry.track_synth_engine[safe_t];
            let pidx = st.telemetry.track_synth_preset[safe_t];
            let mut par = st.telemetry.track_synth_params[safe_t];
            match p {
                "vol" => {
                    par.volume = v.clamp(0.0, 1.2);
                    let _ = cmd_tx.send(TransportCmd::SetSynthVolume(par.volume));
                }
                "col" => {
                    par.color = v.clamp(0.0, 1.0);
                    let _ = cmd_tx.send(TransportCmd::SetSynthColor(par.color));
                }
                "sus" => {
                    st.synth_sustain = !st.synth_sustain;
                    let _ = cmd_tx.send(TransportCmd::SetSynthSustain(st.synth_sustain));
                    return true;
                }
                "mono" => {
                    par.mono_mode = !par.mono_mode;
                    let _ = cmd_tx.send(TransportCmd::SetSynthMono(par.mono_mode));
                }
                _ => return false,
            }
            st.telemetry.track_synth_params[safe_t] = par;
            let _ = cmd_tx.send(TransportCmd::SetTrackSynth {
                track: safe_t,
                engine: eng,
                preset_idx: pidx,
                params: par,
            });
        }
        "note_on" => {
            let midi = (v.round() as i32).clamp(24, 108);
            let _ = cmd_tx.send(TransportCmd::SetDrumsFocus(false));
            let _ = cmd_tx.send(TransportCmd::SetTunerFocus(false));
            let _ = cmd_tx.send(TransportCmd::SetSynthFocus(true));
            let _ = cmd_tx.send(TransportCmd::SynthNoteOn(midi));
        }
        "note_off" => {
            let midi = (v.round() as i32).clamp(24, 108);
            let _ = cmd_tx.send(TransportCmd::SynthNoteOff(midi));
        }
        "notes_batch" => {
            // Single-request chord batch for low-latency Wi-Fi Orchid playback: "off:60,64|on:62,65,69"
            let _ = cmd_tx.send(TransportCmd::SetDrumsFocus(false));
            let _ = cmd_tx.send(TransportCmd::SetTunerFocus(false));
            let _ = cmd_tx.send(TransportCmd::SetSynthFocus(true));
            for seg in p.split('|') {
                if let Some(rest) = seg.strip_prefix("off:") {
                    for tok in rest.split(',') {
                        if let Ok(m) = tok.trim().parse::<i32>() {
                            let _ = cmd_tx.send(TransportCmd::SynthNoteOff(m.clamp(24, 108)));
                        }
                    }
                } else if let Some(rest) = seg.strip_prefix("on:") {
                    for tok in rest.split(',') {
                        if let Ok(m) = tok.trim().parse::<i32>() {
                            let _ = cmd_tx.send(TransportCmd::SynthNoteOn(m.clamp(24, 108)));
                        }
                    }
                }
            }
        }
        "chord" => {
            let root = (v.round() as i32).clamp(36, 72);
            let quality = match k {
                1 => ChordQuality::Minor,
                2 => ChordQuality::Seventh,
                _ => ChordQuality::Major,
            };
            let held = p == "1";
            let _ = cmd_tx.send(TransportCmd::SetSynthFocus(true));
            let _ = cmd_tx.send(TransportCmd::SetChord {
                root_midi: root,
                quality,
                held,
            });
        }
        "strum" => {
            let idx = (v.round() as usize).min(15);
            let _ = cmd_tx.send(TransportCmd::SetSynthFocus(true));
            let _ = cmd_tx.send(TransportCmd::StrumString(idx));
        }
        _ => return false,
    }
    true
}

// ============================================================================
// Embedded Teenage Engineering Mobile Companion Web App (Mixer + Rack + Pedals)
// ============================================================================

const MOBILE_HTML: &str = r##"<!DOCTYPE html>
<html lang="en" data-theme="dark">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no,viewport-fit=cover">
<meta name="apple-mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black-translucent">
<meta name="mobile-web-app-capable" content="yes">
<title>FIHHLAB REMOTE</title>
<style>
:root, html[data-theme="dark"]{
  --chassis:#12141a;--chassis-b:#303440;--panel:#181a22;--panel-b:#383c4a;
  --surface:#080a0e;--surface-alt:#0f1117;--txt:#ecf0f6;--muted:#8f96a6;
  --orange:#f56a2a;--cyan:#38c8e8;--mint:#32d98a;--amber:#f2b830;--coral:#e84855;--violet:#a468f2;
  --fader-cap:#dde2ec;--fader-line:#151820;--accent:#f56a2a;--knob-bg:#2a2e38;
}
html[data-theme="light"]{
  --chassis:#e2e5eb;--chassis-b:#a6acb6;--panel:#f2f4f8;--panel-b:#b6bcc6;
  --surface:#fcfdff;--surface-alt:#ebeef4;--txt:#181b22;--muted:#5e6674;
  --orange:#e85d1e;--cyan:#1296b8;--mint:#1ea866;--amber:#d49410;--coral:#d63644;--violet:#8548d6;
  --fader-cap:#262a34;--fader-line:#f2f4f8;--accent:#e85d1e;--knob-bg:#cfd5df;
}
html[data-theme="field"]{
  --chassis:#42464e;--chassis-b:#626874;--panel:#50555f;--panel-b:#707682;
  --surface:#2c3038;--surface-alt:#383d46;--txt:#f2f5f9;--muted:#bac0cc;
  --orange:#f56a2a;--cyan:#38c8e8;--mint:#32d98a;--amber:#f2b830;--coral:#e84855;--violet:#a468f2;
  --fader-cap:#eef2f7;--fader-line:#242830;--accent:#38c8e8;--knob-bg:#383d46;
}
html[data-theme="wii"]{
  --chassis:#e8ebf0;--chassis-b:#b0c0d0;--panel:#f5f7fa;--panel-b:#8aceec;
  --surface:#fcfdff;--surface-alt:#ebf0f6;--txt:#303842;--muted:#6e7a8a;
  --orange:#34beed;--cyan:#34beed;--mint:#36c88a;--amber:#e8a828;--coral:#e85664;--violet:#7c78e8;
  --fader-cap:#34404e;--fader-line:#fcfdff;--accent:#34beed;--knob-bg:#dde4ec;
}
*{box-sizing:border-box;-webkit-tap-highlight-color:transparent;user-select:none;-webkit-user-select:none;}
html,body{margin:0;padding:0;background:var(--chassis);color:var(--txt);font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;height:100%;width:100%;overflow:hidden;}

#rotateMask,#authMask{display:none;position:fixed;inset:0;z-index:9999;background:var(--chassis);color:var(--txt);flex-direction:column;align-items:center;justify-content:center;gap:14px;padding:24px;text-align:center;}
.rot-box{width:76px;height:46px;border:2px solid var(--accent);border-radius:10px;position:relative;animation:tilt 1.8s ease-in-out infinite;}
.rot-box::after{content:"";position:absolute;right:5px;top:50%;width:4px;height:12px;margin-top:-6px;border-radius:2px;background:var(--accent);}
@keyframes tilt{0%,100%{transform:rotate(-90deg);}50%{transform:rotate(0deg);}}
@media (orientation: portrait){#rotateMask{display:flex;}.app{display:none!important;}}

/* Fullscreen entry splash banner */
#fsSplash{position:fixed;inset:0;z-index:8000;background:rgba(8,10,14,0.88);display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px;backdrop-filter:blur(6px);}
.fs-go{padding:14px 26px;border-radius:10px;background:var(--accent);color:#fff;border:none;font-family:inherit;font-size:14px;font-weight:700;letter-spacing:1.2px;cursor:pointer;box-shadow:0 6px 20px rgba(0,0,0,0.5);}

.app{display:flex;flex-direction:column;height:100%;width:100%;padding:env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);}
.hdr{display:flex;align-items:center;justify-content:space-between;padding:6px 10px;background:linear-gradient(to bottom,var(--panel),var(--surface-alt));border-bottom:1.5px solid var(--panel-b);gap:8px;flex-shrink:0;box-shadow:0 2px 10px rgba(0,0,0,0.28);}
.brand{display:flex;align-items:center;gap:7px;font-weight:800;font-size:11.5px;letter-spacing:1.3px;white-space:nowrap;}
.dot{width:8px;height:8px;border-radius:50%;background:var(--coral);flex-shrink:0;transition:background 180ms,box-shadow 180ms;}
.dot.ok{background:var(--mint);box-shadow:0 0 10px var(--mint);}
.bpm{color:var(--cyan);font-size:10px;font-weight:700;padding:3px 7px;border-radius:5px;background:var(--surface);border:1px solid var(--panel-b);box-shadow:inset 0 1px 3px rgba(0,0,0,0.4);}
.transport{display:flex;gap:4px;align-items:center;flex-wrap:nowrap;}
.tabs{display:flex;gap:3px;align-items:center;background:var(--surface);padding:3px;border-radius:8px;border:1px solid var(--panel-b);}
.tabs .btn{border:none;min-height:28px;padding:5px 10px;border-radius:6px;background:transparent;}
.btn{background:var(--surface-alt);color:var(--txt);border:1px solid var(--panel-b);border-radius:7px;padding:6px 11px;min-height:33px;font-family:inherit;font-size:10px;font-weight:700;letter-spacing:0.6px;cursor:pointer;white-space:nowrap;display:inline-flex;align-items:center;justify-content:center;transition:transform 70ms,background 120ms,border-color 120ms,box-shadow 120ms;box-shadow:0 1px 2px rgba(0,0,0,0.25);}
.tbtn{min-width:38px;min-height:34px;padding:0 10px;font-size:15px;line-height:1;}
.btn:active{transform:translateY(1px) scale(0.96);}
.btn.tab-on{background:var(--accent);color:#fff;border-color:var(--accent);box-shadow:0 2px 8px rgba(0,0,0,0.35);}
.btn.on-mint{background:var(--mint);color:#09140e;border-color:var(--mint);box-shadow:0 0 10px rgba(50,217,138,0.35);}
.btn.on-coral{background:var(--coral);color:#fff;border-color:var(--coral);box-shadow:0 0 10px rgba(232,72,85,0.4);}
.btn.on-amber{background:var(--amber);color:#141008;border-color:var(--amber);}
.btn.on-cyan{background:var(--cyan);color:#06141a;border-color:var(--cyan);}
.btn.on-orange{background:var(--orange);color:#fff;border-color:var(--orange);box-shadow:0 0 10px rgba(245,106,42,0.38);}
.btn.on-violet{background:var(--violet);color:#fff;border-color:var(--violet);}

.body{flex:1;min-height:0;overflow:hidden;padding:7px;position:relative;}
.hidden{display:none!important;}

/* HARDWARE VERTICAL FADER */
.vf-wrap{display:flex;flex-direction:column;align-items:center;gap:3px;height:100%;min-height:0;touch-action:none;}
.vf-stage{flex:1;min-height:72px;display:flex;align-items:stretch;justify-content:center;gap:5px;position:relative;}
.vf-ticks{display:flex;flex-direction:column;justify-content:space-between;padding:8px 0;font-size:7.5px;color:var(--muted);text-align:right;width:18px;}
.vf-track{position:relative;width:36px;height:100%;background:var(--surface);border:1px solid var(--panel-b);border-radius:7px;touch-action:none;}
.vf-slot{position:absolute;left:50%;top:10px;bottom:10px;width:5px;margin-left:-2.5px;background:#050608;border-radius:2px;overflow:hidden;}
.vf-fill{position:absolute;left:0;right:0;bottom:0;height:50%;background:var(--cyan);opacity:0.88;border-radius:2px;}
.vf-cap{position:absolute;left:3px;right:3px;height:24px;background:var(--fader-cap);border:1px solid rgba(0,0,0,0.75);border-radius:5px;box-shadow:0 2px 6px rgba(0,0,0,0.55);display:flex;align-items:center;justify-content:center;pointer-events:none;}
.vf-cap::after{content:"";width:70%;height:2px;background:var(--fader-line);border-radius:1px;}
.vf-lbl{font-size:8.5px;font-weight:700;color:var(--muted);letter-spacing:0.4px;}
.vf-val{font-size:9px;font-weight:700;color:var(--txt);}

/* HARDWARE ROTARY KNOB */
.knob-wrap{display:flex;flex-direction:column;align-items:center;gap:2px;touch-action:none;cursor:ns-resize;}
.knob-svg{display:block;overflow:visible;}
.knob-lbl{font-size:8px;font-weight:700;letter-spacing:0.3px;opacity:0.9;}

/* MIXER — LOCKED BY DEFAULT, DOUBLE-TAP TO UNLOCK INLINE IN TRACK COLOR + FREEZE SCROLL */
.mixer-row{display:flex;gap:7px;height:100%;overflow-x:auto;overflow-y:hidden;-webkit-overflow-scrolling:touch;padding-bottom:2px;}
.mixer-row.scroll-locked{overflow-x:hidden;touch-action:none;}
.strip{min-width:104px;width:104px;height:100%;background:var(--panel);border:1.5px solid var(--panel-b);border-radius:8px;padding:6px 5px;display:flex;flex-direction:column;align-items:center;gap:4px;flex-shrink:0;transition:border-color 120ms,background 120ms;}
.strip.master{border-color:var(--panel-b);min-width:110px;width:110px;}
.strip.locked .vf-track,.strip.locked .pan-bar{pointer-events:none;opacity:0.78;}
.strip.unlocked{border-color:var(--tcol,var(--accent));box-shadow:inset 0 0 0 1px var(--tcol,var(--accent)),0 0 12px rgba(0,0,0,0.35);}
.strip.unlocked .vf-track,.strip.unlocked .pan-bar{pointer-events:auto;opacity:1;}
.strip-hint{font-size:7px;color:var(--muted);letter-spacing:0.5px;text-align:center;}
.strip.unlocked .strip-hint{color:var(--tcol,var(--accent));font-weight:700;}
.t-hdr{width:100%;display:flex;justify-content:space-between;align-items:center;font-size:10px;font-weight:700;}
.role{font-size:7.5px;padding:1px 4px;border-radius:3px;background:var(--surface);color:var(--cyan);border:1px solid var(--panel-b);}
.vu-pair{display:flex;gap:2px;height:100%;align-items:stretch;}
.vu-track{width:6px;height:100%;background:var(--surface);border:1px solid var(--panel-b);border-radius:3px;overflow:hidden;display:flex;flex-direction:column;justify-content:flex-end;position:relative;}
.vu-fill{width:100%;height:0%;background:linear-gradient(to top,var(--mint) 0%,var(--mint) 64%,var(--amber) 82%,var(--coral) 96%);will-change:height;}
.pan-bar{width:100%;height:16px;background:var(--surface);border:1px solid var(--panel-b);border-radius:4px;position:relative;touch-action:none;}
.pan-ctr{position:absolute;left:50%;top:2px;bottom:2px;width:1px;background:var(--panel-b);}
.pan-ind{position:absolute;top:2px;bottom:2px;width:8px;margin-left:-4px;background:var(--cyan);border-radius:2px;left:50%;pointer-events:none;}
.ms-row{display:flex;gap:3px;width:100%;}
.ms-btn{flex:1;padding:6px 0;font-size:9.5px;font-weight:700;border-radius:5px;border:1px solid var(--panel-b);background:var(--surface-alt);color:var(--txt);text-align:center;cursor:pointer;}
.ms-btn.m-on{background:var(--amber);color:#111;border-color:var(--amber);}
.ms-btn.s-on{background:var(--cyan);color:#111;border-color:var(--cyan);}
.ms-btn.r-on{background:var(--coral);color:#fff;border-color:var(--coral);}

/* MODAL / TRACK INSPECTOR / PRESET CAROUSEL / INSTRUMENT PICKER */
.modal-bg{position:fixed;inset:0;z-index:7000;background:rgba(6,8,12,0.78);display:flex;align-items:center;justify-content:center;padding:12px;backdrop-filter:blur(4px);}
.modal-card{background:var(--panel);border:1.5px solid var(--accent);border-radius:12px;padding:12px;max-width:92vw;max-height:88vh;display:flex;flex-direction:column;gap:10px;box-shadow:0 12px 36px rgba(0,0,0,0.65);}
.modal-hdr{display:flex;justify-content:space-between;align-items:center;gap:10px;border-bottom:1px solid var(--panel-b);padding-bottom:8px;font-size:12px;font-weight:700;}
.focus-body{display:flex;gap:18px;align-items:stretch;height:210px;min-width:340px;}
.focus-side{display:flex;flex-direction:column;justify-content:space-between;gap:10px;min-width:170px;}

/* SPLIT LAYOUT */
.split{display:flex;gap:7px;height:100%;}
.side-tracks{width:84px;flex-shrink:0;display:flex;flex-direction:column;gap:4px;overflow-y:auto;-webkit-overflow-scrolling:touch;}
.tpill{padding:8px 6px;border-radius:6px;background:var(--panel);border:1px solid var(--panel-b);font-size:9.5px;font-weight:700;cursor:pointer;display:flex;justify-content:space-between;align-items:center;}
.tpill.active{background:var(--accent);border-color:var(--accent);color:#fff;}
.main-pane{flex:1;min-width:0;height:100%;display:flex;flex-direction:column;gap:6px;overflow:hidden;}

/* RACK FX */
.fx-row{display:flex;gap:7px;flex:1;min-height:0;overflow-x:auto;overflow-y:hidden;-webkit-overflow-scrolling:touch;}
.fx-card{min-width:162px;flex:1;background:var(--panel);border:1px solid var(--panel-b);border-radius:8px;padding:8px;display:flex;flex-direction:column;gap:6px;}
.fx-hdr{display:flex;justify-content:space-between;align-items:center;font-size:9.5px;font-weight:700;letter-spacing:0.6px;flex-shrink:0;}
.fx-faders{flex:1;min-height:0;display:flex;justify-content:space-around;align-items:stretch;gap:6px;}

/* PEDALBOARD */
.amp-top{display:flex;align-items:center;gap:6px;background:var(--panel);border:1px solid var(--panel-b);border-radius:8px;padding:5px 8px;flex-shrink:0;overflow-x:auto;}
.amp-name{font-size:10px;font-weight:700;color:var(--amber);white-space:nowrap;padding:0 4px;}
.amp-knobs-row{display:flex;align-items:center;gap:8px;margin-left:auto;}
.board{flex:1;min-height:0;background:var(--surface);border:1px solid var(--panel-b);border-radius:8px;padding:8px 10px;display:flex;align-items:stretch;gap:0;overflow-x:auto;overflow-y:hidden;-webkit-overflow-scrolling:touch;}
.cable{width:14px;flex-shrink:0;display:flex;align-items:center;justify-content:center;}
.cable svg{width:14px;height:28px;overflow:visible;}
.pedal{min-width:148px;width:148px;border-radius:8px;padding:6px 7px;border:1.5px solid rgba(255,255,255,0.28);display:flex;flex-direction:column;justify-content:space-between;flex-shrink:0;color:#fff;position:relative;box-shadow:0 4px 12px rgba(0,0,0,0.48);}
.pedal.wide{min-width:170px;width:170px;}
.pedal.round{border-radius:22px;}
.pedal.off{opacity:0.50;filter:saturate(0.42);}
.pedal.light-txt{color:#181a20;border-color:rgba(0,0,0,0.35);}
.p-bar{display:flex;justify-content:space-between;align-items:center;width:100%;}
.pmv{background:rgba(0,0,0,0.38);color:#fff;border:1px solid rgba(255,255,255,0.22);border-radius:4px;width:22px;height:20px;font-size:11px;font-weight:700;cursor:pointer;display:flex;align-items:center;justify-content:center;}
.p-led{width:8px;height:8px;border-radius:50%;background:#2a1616;border:1px solid #000;}
.pedal.on .p-led{background:#ff4236;box-shadow:0 0 10px #ff4236;}
.p-band{width:100%;padding:2px 4px;border-radius:3px;text-align:center;}
.p-title{font-size:9.5px;font-weight:700;letter-spacing:0.6px;}
.p-sub{font-size:7px;opacity:0.8;}
.p-knobs{display:flex;justify-content:space-around;align-items:center;gap:2px;}
.stomp{padding:8px 4px;border-radius:5px;background:rgba(0,0,0,0.46);border:1px solid rgba(255,255,255,0.28);color:#fff;font-family:inherit;font-size:9.5px;font-weight:700;letter-spacing:1px;cursor:pointer;display:flex;align-items:center;justify-content:center;gap:6px;}
.stomp-btn{width:10px;height:10px;border-radius:50%;background:radial-gradient(circle at 35% 35%,#fff,#8e96a4);border:1px solid #111;}
.stomp.treadle{background:repeating-linear-gradient(to bottom,#1c1e24,#1c1e24 3px,#2a2d36 3px,#2a2d36 5px);}
.stomp:active{transform:scale(0.95);}
.empty-inst{flex:1;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:12px;background:var(--panel);border:1px solid var(--panel-b);border-radius:8px;padding:18px;text-align:center;}

/* PICKER GRIDS */
.search-in{background:var(--surface);color:var(--txt);border:1px solid var(--panel-b);border-radius:6px;padding:7px 10px;font-family:inherit;font-size:11px;width:100%;}
.pick-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(160px,1fr));gap:6px;overflow-y:auto;max-height:56vh;padding-right:4px;}
.pick-item{background:var(--surface-alt);border:1px solid var(--panel-b);border-radius:7px;padding:9px 10px;cursor:pointer;text-align:left;font-family:inherit;color:var(--txt);}
.pick-item.sel{border-color:var(--accent);background:rgba(245,106,42,0.16);}

/* SYNTHS + ORCHID HARDWARE DECK */
.syn-top{display:flex;align-items:center;gap:5px;background:var(--panel);border:1px solid var(--panel-b);border-radius:9px;padding:5px 8px;flex-shrink:0;overflow-x:auto;box-shadow:0 2px 8px rgba(0,0,0,0.2);}
.syn-play{flex:1;min-height:0;background:var(--surface);border:1.5px solid var(--panel-b);border-radius:10px;padding:8px;display:flex;gap:8px;overflow:hidden;touch-action:none;box-shadow:inset 0 2px 10px rgba(0,0,0,0.45);}
.piano{position:relative;flex:1;height:100%;display:flex;gap:2px;touch-action:none;padding-top:5px;border-top:3px solid #9c242c;border-radius:4px;}
.piano.orchid-kb{border-top-color:var(--mint);}
.wkey{flex:1;height:100%;background:linear-gradient(to bottom,#f6f7fa 0%,#e5e9f0 88%,#cfd5e0 100%);border:1px solid #222630;border-radius:0 0 7px 7px;display:flex;align-items:flex-end;justify-content:center;padding-bottom:7px;font-size:9px;font-weight:700;color:#4a5262;position:relative;box-shadow:inset 0 -4px 0 rgba(0,0,0,0.12);transition:background 55ms;}
.wkey.down{background:linear-gradient(to bottom,var(--orange),#d45218);color:#fff;box-shadow:inset 0 -1px 0 rgba(0,0,0,0.2);}
.wkey.o-root{background:linear-gradient(to bottom,var(--orange),#d64d14);color:#fff;}
.wkey.o-tone{background:linear-gradient(to bottom,var(--mint),#1cb872);color:#06160e;}
.wkey.o-bass{background:linear-gradient(to bottom,var(--amber),#d49514);color:#141006;}
.bkey{position:absolute;top:5px;height:58%;width:5.4%;background:linear-gradient(to bottom,#323744 0%,#151820 82%,#0c0e13 100%);border:1px solid #000;border-radius:0 0 5px 5px;z-index:5;box-shadow:0 4px 8px rgba(0,0,0,0.55),inset 1px 0 0 rgba(255,255,255,0.14);transition:background 55ms;}
.piano.orchid-kb .bkey{width:8.2%;}
.bkey.down{background:linear-gradient(to bottom,var(--cyan),#1a8fa8);}
.bkey.o-root{background:linear-gradient(to bottom,var(--orange),#c44412);}
.bkey.o-tone{background:linear-gradient(to bottom,var(--mint),#17995e);}
.bkey.o-bass{background:linear-gradient(to bottom,var(--amber),#c48810);}

/* ORCHID TOUCH CONSOLE */
.orc-left{width:44%;min-width:255px;display:flex;flex-direction:column;gap:5px;height:100%;}
.orc-oled{background:#06080c;border:1.5px solid var(--panel-b);border-radius:8px;padding:6px 9px;display:flex;align-items:center;justify-content:space-between;gap:6px;box-shadow:inset 0 2px 8px rgba(0,0,0,0.7);}
.orc-chord{font-size:17px;font-weight:800;letter-spacing:0.6px;color:var(--orange);line-height:1;}
.orc-meta{font-size:9px;font-weight:700;color:var(--amber);letter-spacing:0.5px;}
.orc-grid{flex:1;display:grid;grid-template-columns:repeat(4,1fr);grid-template-rows:repeat(2,1fr);gap:5px;touch-action:none;}
.obtn{background:linear-gradient(to bottom,var(--panel),var(--surface-alt));border:1.5px solid var(--panel-b);border-radius:8px;color:var(--txt);font-family:inherit;font-size:11px;font-weight:800;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:2px;cursor:pointer;position:relative;box-shadow:0 2px 5px rgba(0,0,0,0.35);}
.obtn::after{content:"";width:14px;height:3px;border-radius:2px;background:rgba(255,255,255,0.14);}
.obtn.type-on{background:linear-gradient(to bottom,var(--orange),#d45218);border-color:#ffb088;color:#120804;box-shadow:0 0 12px rgba(245,106,42,0.5);}
.obtn.type-on::after{background:#fff;}
.obtn.ext-on{background:linear-gradient(to bottom,var(--cyan),#1e9ec0);border-color:#a8ecff;color:#05141a;box-shadow:0 0 12px rgba(56,200,232,0.45);}
.obtn.ext-on::after{background:#fff;}
.orc-row{display:flex;gap:4px;align-items:center;}
.orc-row .btn{min-height:28px;padding:4px 7px;font-size:9px;flex:1;}
.orc-modes{display:grid;grid-template-columns:repeat(6,1fr);gap:3px;}
.orc-modes .btn{min-height:26px;padding:3px 2px;font-size:8.5px;}
.orc-sub{display:flex;align-items:center;gap:5px;background:var(--panel);border:1px solid var(--panel-b);border-radius:7px;padding:4px 7px;min-height:30px;}
.orc-range{flex:1;accent-color:var(--mint);height:16px;}

.omni-chords{width:54%;display:flex;flex-direction:column;gap:5px;}
.omni-q{display:flex;gap:4px;}
.omni-q .btn{flex:1;padding:6px 4px;}
.omni-grid{flex:1;display:grid;grid-template-columns:repeat(4,1fr);gap:5px;}
.cbtn{background:var(--panel);border:1px solid var(--panel-b);border-radius:7px;color:var(--txt);font-family:inherit;font-size:12px;font-weight:700;display:flex;align-items:center;justify-content:center;cursor:pointer;}
.cbtn.held{background:var(--orange);border-color:var(--orange);color:#fff;box-shadow:0 0 12px rgba(245,106,42,0.5);}
.strumplate{flex:1;background:linear-gradient(to right,#191c24,#252a36,#191c24);border:1.5px solid var(--panel-b);border-radius:8px;display:flex;flex-direction:column;justify-content:space-between;padding:5px 8px;touch-action:none;}
.s-wire{flex:1;display:flex;align-items:center;}
.s-wire::before{content:"";width:100%;height:2px;background:rgba(195,205,220,0.36);border-radius:1px;transition:background 60ms;}
.s-wire.lit::before{background:var(--amber);height:3.5px;box-shadow:0 0 10px var(--amber);}
</style>
</head>
<body>
<div id="rotateMask">
  <div class="rot-box"></div>
  <div style="font-size:13px;font-weight:700;letter-spacing:1.4px;">FIHHLAB REMOTE</div>
  <div style="font-size:11px;color:var(--muted);">ROTATE PHONE TO LANDSCAPE</div>
</div>
<div id="authMask">
  <div style="font-size:14px;font-weight:700;color:var(--coral);">SESSION EXPIRED</div>
  <div style="font-size:11px;color:var(--muted);">SCAN THE NEW QR CODE ON YOUR PC</div>
</div>
<div id="fsSplash">
  <div style="font-size:15px;font-weight:700;letter-spacing:1.6px;">FIHHLAB REMOTE</div>
  <button class="fs-go" onclick="enterFullscreenSplash()">ENTER FULLSCREEN</button>
  <button class="btn" onclick="document.getElementById('fsSplash').classList.add('hidden')">CONTINUE</button>
</div>
<div class="app">
  <div class="hdr">
    <div class="brand">
      <div id="dot" class="dot"></div>
      <span>FIHHLAB</span>
      <span id="bpmBadge" class="bpm">120 BPM</span>
    </div>
    <div class="transport">
      <button class="btn" onclick="send('rew')">REW</button>
      <button id="bPlay" class="btn" onclick="send('play')">PLAY</button>
      <button id="bRec" class="btn" onclick="send('rec')">REC</button>
      <button id="bMon" class="btn" onclick="send('mon')">MON</button>
      <button id="bMtr" class="btn" onclick="send('mtr')">MTR</button>
      <button id="bLoop" class="btn" onclick="send('loop')">LOOP</button>
      <button id="bFs" class="btn" onclick="toggleFullscreen()">FULL</button>
    </div>
    <div class="tabs">
      <button id="tabMixer" class="btn tab-on" onclick="setTab('mixer')">MIXER</button>
      <button id="tabRack" class="btn" onclick="setTab('rack')">RACK</button>
      <button id="tabPedals" class="btn" onclick="setTab('pedals')">PEDALS</button>
      <button id="tabSynth" class="btn" onclick="setTab('synth')">SYNTH</button>
    </div>
  </div>
  <div class="body">
    <div id="viewMixer" class="mixer-row"></div>
    <div id="viewRack" class="split hidden">
      <div id="rackPick" class="side-tracks"></div>
      <div class="main-pane"><div id="rackCards" class="fx-row"></div></div>
    </div>
    <div id="viewPedals" class="split hidden">
      <div id="pedalPick" class="side-tracks"></div>
      <div id="pedalMain" class="main-pane">
        <div id="ampBar" class="amp-top"></div>
        <div id="pedalGrid" class="board"></div>
      </div>
    </div>
    <div id="viewSynth" class="split hidden">
      <div id="synthPick" class="side-tracks"></div>
      <div class="main-pane">
        <div id="synthTop" class="syn-top"></div>
        <div id="synthPlay" class="syn-play"></div>
      </div>
    </div>
  </div>
</div>
<div id="modalRoot" class="modal-bg hidden" onclick="if(event.target===this) closeModal()"></div>
<script>
const TOKEN=new URLSearchParams(location.search).get('k')||'';
const THEMES=['dark','light','field','wii'];
const TCOLS=['#38c8e8','#f56a2a','#32d98a','#f2b830','#a468f2','#e84855','#58a6ff','#ff7eb6','#7ee787','#ffa657','#d2a8ff','#79c0ff'];
const PEDAL_META={
  pitch:{n:'DROP PITCH',sub:'E STD (0)',bg:'#ae1826',ac:'#ffe0e4',k:['TUNE','TONE','MIX'],w:true,st:8},
  comp:{n:'DYNA COMP',sub:'MXR COMP',bg:'#ba2420',ac:'#ffc6b0',k:['SENS','ATK','OUT'],st:0},
  klon:{n:'CENTAUR',sub:'KLON GOLD',bg:'#c6a65c',ac:'#701822',k:['GAIN','TREB','OUT'],lt:true,w:true,st:0},
  od:{n:'TS-9 TUBE',sub:'SCREAMER',bg:'#1c9448',ac:'#b9ffc8',k:['DRV','TONE','LVL'],st:2},
  rat:{n:'PROCO RAT',sub:'RAT 2 DIST',bg:'#181a1e',ac:'#eceef4',k:['DIST','FLTR','VOL'],st:7},
  dist:{n:'BOSS DS-1',sub:'DISTORTION',bg:'#e46612',ac:'#ffe09b',k:['DIST','TONE','LVL'],st:1},
  fuzz:{n:'BIG MUFF',sub:'PI FUZZ',bg:'#ced2da',ac:'#c61c2a',k:['SUS','TONE','VOL'],lt:true,w:true,st:3},
  ff:{n:'FUZZ FACE',sub:'DALLAS FUZZ',bg:'#208aa4',ac:'#d0f6ff',k:['VOL','FUZZ','BIAS'],rd:true,st:5},
  phaser:{n:'PHASE 90',sub:'MXR PHASER',bg:'#e05814',ac:'#ffd894',k:['RATE','DPTH','FDBK'],st:0},
  flanger:{n:'BOSS BF-2',sub:'FLANGER',bg:'#942a80',ac:'#f5c3ff',k:['MAN','RATE','RES'],st:1},
  chorus:{n:'SMALL CLONE',sub:'EHX CHORUS',bg:'#24628a',ac:'#aff0ff',k:['RATE','DPTH','MIX'],st:0},
  trem:{n:'BOSS TR-2',sub:'TREMOLO',bg:'#187656',ac:'#afffd7',k:['RATE','DPTH','WAVE'],st:1},
  delay:{n:'RE-201 ECHO',sub:'SPACE TAPE',bg:'#1c2420',ac:'#70e89c',k:['TIME','RGN','MIX'],w:true,st:6},
  surfy:{n:'SURFYBEAR',sub:'SPRING TANK',bg:'#44a898',ac:'#f6eac0',k:['DWELL','TONE','MIX'],w:true,st:4},
  reverb:{n:'HALL VERB',sub:'REVERB',bg:'#7a1c38',ac:'#ffb8ce',k:['DEC','TONE','MIX'],st:0},
};
const NOTES=['C','C#','D','D#','E','F','F#','G','G#','A','A#','B'];
let state=null, catalog=null, curTab='mixer', selTrack=0, draggingKey=null, lastSend=0;
let builtTrackCount=-1, builtPedalSig='', builtSynthMode='', unlockedStrip=null;
let synthOctave=4, omniQuality=0, omniRoot=60, omniLatched=false;
const ORCHID_VOICINGS=['CLOSE','INV 1','INV 2','DROP 2','OPEN','SHELL','LOW','HIGH','WIDE'];
const ORCHID_MODES=['CHORD','STRUM','SLOP','ARP','HARP','PAT'];
const ORCHID_ARP_DIRS=['UP','DN','U/D','RND'];
const ORCHID_DIVS=[['1/4',1.0],['1/8',0.5],['1/16',0.25],['1/8T',1/3]];
const ORCHID_PATS=[
  ['PULSE',[1,0,1,0,1,0,1,0,1,0,1,0,1,0,1,0]],
  ['SYNCO',[1,0,0,1,0,0,1,0,0,1,0,0,1,0,1,0]],
  ['HOUSE',[1,0,0,1,0,0,1,0,0,0,1,0,1,0,0,0]],
  ['STAB', [1,0,0,0,0,0,1,0,0,1,0,0,0,0,1,0]],
];
const orc={
  on:false, base:-1, ext:[false,false,false,false], voicing:0, mode:0, amount:0.35,
  arpDir:0, divIdx:1, patIdx:1, bassOn:true, hold:false,
  activeRoot:null, sounding:[], bassNote:null, timers:[], seqTimer:null, seqStep:0, arpLast:null,
  keyEls:new Map(),
};
function orchidHasChord(){ return orc.base>=0 || orc.ext.some(Boolean); }
function sendBatch(offs, ons){
  const parts=[];
  if(offs.length) parts.push('off:'+offs.join(','));
  if(ons.length) parts.push('on:'+ons.join(','));
  if(parts.length) send('notes_batch',{t:selTrack,p:parts.join('|')});
}
function orchidChordName(root){
  if(!orchidHasChord()) return orc.activeRoot!==null ? NOTES[((root%12)+12)%12] : 'FREE';
  const r=NOTES[((root%12)+12)%12];
  const base=orc.base>=0?orc.base:2;
  const [e6,em7,emaj7,e9]=orc.ext;
  let suf='';
  if(base===2){ // MAJ
    if(e6&&em7) suf='13'; else if(e6&&emaj7) suf='maj13'; else if(em7&&emaj7) suf='11';
    else if(e6&&e9) suf='6/9'; else if(e6) suf='6'; else if(em7&&e9) suf='9';
    else if(em7) suf='7'; else if(emaj7&&e9) suf='maj9'; else if(emaj7) suf='maj7'; else if(e9) suf='add9';
  } else if(base===1){ // MIN
    if(e6&&em7) suf='m13'; else if(e6&&emaj7) suf='m(maj13)'; else if(em7&&emaj7) suf='m11';
    else if(e6&&e9) suf='m6/9'; else if(e6) suf='m6'; else if(em7&&e9) suf='m9';
    else if(em7) suf='m7'; else if(emaj7&&e9) suf='m(maj9)'; else if(emaj7) suf='m(maj7)';
    else if(e9) suf='m(add9)'; else suf='m';
  } else if(base===0){ // DIM
    if(emaj7) suf='dim(maj7)'; else if(e6&&em7) suf='m7b5(13)'; else if(e6) suf='dim7';
    else if(em7&&e9) suf='m9b5'; else if(em7) suf='m7b5'; else if(e9) suf='dim(add9)'; else suf='dim';
  } else { // SUS
    if(e6&&em7) suf='13sus4'; else if(e6&&emaj7) suf='maj13sus4'; else if(em7&&emaj7) suf='11sus4';
    else if(e9&&!e6&&!em7&&!emaj7) suf='sus2'; else if(e6) suf='sus4(6)';
    else if(em7&&e9) suf='9sus4'; else if(em7) suf='7sus4'; else if(emaj7) suf='maj7sus4'; else suf='sus4';
  }
  return r+suf;
}
function orchidBuildNotes(root){
  if(!orchidHasChord()) return [Math.max(36,Math.min(96,root))];
  const base=orc.base>=0?orc.base:2;
  const [e6,em7,emaj7,e9]=orc.ext;
  let ivs=base===2?[0,4,7]:base===1?[0,3,7]:base===0?[0,3,6]:(e9&&!e6&&!em7&&!emaj7?[0,2,7]:[0,5,7]);
  if(e6) ivs.push(9);
  if(em7) ivs.push(10);
  if(emaj7) ivs.push(11);
  if(e9 && !(base===3&&!e6&&!em7&&!emaj7)) ivs.push(14);
  if(em7&&emaj7) ivs.push(17);
  let notes=[...new Set(ivs.map(iv=>Math.max(36,Math.min(96,root+iv))))].sort((a,b)=>a-b);
  const v=orc.voicing;
  if(v===1&&notes.length>=3) notes[0]=Math.min(96,notes[0]+12);
  else if(v===2&&notes.length>=3){ notes[0]=Math.min(96,notes[0]+12); notes[1]=Math.min(96,notes[1]+12); }
  else if(v===3&&notes.length>=3) notes[notes.length-2]=Math.max(36,notes[notes.length-2]-12);
  else if(v===4&&notes.length>=3) notes[1]=Math.min(96,notes[1]+12);
  else if(v===5){ if(notes.length>=4) notes.splice(2,1); else if(notes.length===3) notes[1]=Math.min(96,notes[1]+12); }
  else if(v===6) notes=notes.map(n=>Math.max(36,n-12));
  else if(v===7) notes=notes.map(n=>Math.min(96,n+12));
  else if(v===8&&notes.length>=3){ const top=Math.min(96,notes[0]+12); notes[1]=Math.min(96,notes[1]+12); notes.push(top); }
  return [...new Set(notes)].sort((a,b)=>a-b);
}
function orchidBassMidi(root){
  let b=root-12;
  while(b>52) b-=12;
  while(b<28) b+=12;
  return b;
}
function orchidRefreshHighlights(){
  orc.keyEls.forEach((el,m)=>{
    el.classList.remove('o-root','o-tone','o-bass');
    if(orc.activeRoot===m) el.classList.add('o-root');
    else if(orc.bassNote===m) el.classList.add('o-bass');
    else if(orc.sounding.includes(m)) el.classList.add('o-tone');
  });
  const chEl=document.getElementById('orcChordLbl');
  const mtEl=document.getElementById('orcMetaLbl');
  if(chEl) chEl.textContent=orchidChordName(orc.activeRoot ?? ((synthOctave+1)*12));
  if(mtEl) mtEl.textContent=ORCHID_VOICINGS[orc.voicing]+' · '+ORCHID_MODES[orc.mode];
}
function orchidReleaseAll(){
  orc.timers.forEach(t=>clearTimeout(t)); orc.timers=[];
  if(orc.seqTimer){ clearInterval(orc.seqTimer); orc.seqTimer=null; }
  const offs=[...orc.sounding];
  if(orc.bassNote!==null && !offs.includes(orc.bassNote)) offs.push(orc.bassNote);
  if(orc.arpLast!==null && !offs.includes(orc.arpLast)) offs.push(orc.arpLast);
  orc.sounding=[]; orc.bassNote=null; orc.arpLast=null; orc.activeRoot=null;
  if(offs.length) sendBatch(offs,[]);
  orchidRefreshHighlights();
}
function orchidTrigger(root){
  orc.timers.forEach(t=>clearTimeout(t)); orc.timers=[];
  if(orc.seqTimer){ clearInterval(orc.seqTimer); orc.seqTimer=null; }
  const offs=[...orc.sounding];
  if(orc.bassNote!==null && !offs.includes(orc.bassNote)) offs.push(orc.bassNote);
  if(orc.arpLast!==null && !offs.includes(orc.arpLast)) offs.push(orc.arpLast);
  orc.sounding=[]; orc.bassNote=null; orc.arpLast=null;
  orc.activeRoot=root;
  const notes=orchidBuildNotes(root);
  const ons=[];
  if(orc.bassOn && orchidHasChord()){ orc.bassNote=orchidBassMidi(root); ons.push(orc.bassNote); }
  const mode=orc.mode;
  const bpm=Math.max(40,Math.min(260,state?.bpm||120));
  if(mode===0){ // CHORD
    notes.forEach(n=>{ orc.sounding.push(n); ons.push(n); });
    sendBatch(offs,ons);
  } else if(mode===1){ // STRUM
    const stepMs=10+orc.amount*75;
    if(notes.length){ orc.sounding.push(notes[0]); ons.push(notes[0]); }
    sendBatch(offs,ons);
    notes.slice(1).forEach((n,idx)=>{
      orc.timers.push(setTimeout(()=>{ orc.sounding.push(n); send('note_on',{t:selTrack,v:n}); orchidRefreshHighlights(); }, (idx+1)*stepMs));
    });
  } else if(mode===2){ // SLOP
    const maxMs=8+orc.amount*50;
    if(notes.length){ orc.sounding.push(notes[0]); ons.push(notes[0]); }
    sendBatch(offs,ons);
    notes.slice(1).forEach(n=>{
      orc.timers.push(setTimeout(()=>{ orc.sounding.push(n); send('note_on',{t:selTrack,v:n}); orchidRefreshHighlights(); }, Math.random()*maxMs));
    });
  } else if(mode===4){ // HARP
    const harp=[...notes,...notes.map(n=>n+12).filter(n=>n<=104)];
    const stepMs=18+(1-orc.amount)*55;
    if(harp.length){ orc.sounding.push(harp[0]); ons.push(harp[0]); }
    sendBatch(offs,ons);
    harp.slice(1).forEach((n,idx)=>{
      orc.timers.push(setTimeout(()=>{ orc.sounding.push(n); send('note_on',{t:selTrack,v:n}); orchidRefreshHighlights(); }, (idx+1)*stepMs));
    });
  } else if(mode===3){ // ARP
    sendBatch(offs,ons);
    orc.seqStep=0;
    const stepMs=Math.max(45,(60000/bpm)*ORCHID_DIVS[orc.divIdx][1]);
    const tick=()=>{
      if(orc.activeRoot===null) return;
      const cur=orchidBuildNotes(orc.activeRoot); if(!cur.length) return;
      const len=cur.length;
      let idx=0;
      if(orc.arpDir===0) idx=orc.seqStep%len;
      else if(orc.arpDir===1) idx=(len-1)-(orc.seqStep%len);
      else if(orc.arpDir===2){ const cyc=Math.max(1,(len-1)*2); const pos=orc.seqStep%cyc; idx=pos<len?pos:cyc-pos; }
      else idx=Math.floor(Math.random()*len);
      const n=cur[idx];
      const boff=orc.arpLast!==null?[orc.arpLast]:[];
      orc.arpLast=n; orc.sounding=[n];
      sendBatch(boff,[n]);
      orc.seqStep++;
      orchidRefreshHighlights();
    };
    tick();
    orc.seqTimer=setInterval(tick,stepMs);
  } else if(mode===5){ // PAT
    sendBatch(offs,ons);
    orc.seqStep=0;
    const stepMs=Math.max(45,(60000/bpm)*0.25);
    const tick=()=>{
      if(orc.activeRoot===null) return;
      const pat=ORCHID_PATS[orc.patIdx][1];
      if(pat[orc.seqStep%16]){
        const cur=orchidBuildNotes(orc.activeRoot);
        const boff=[...orc.sounding];
        orc.sounding=[...cur];
        sendBatch(boff,cur);
        orchidRefreshHighlights();
        const gate=Math.max(30,(0.35+orc.amount*0.52)*stepMs);
        orc.timers.push(setTimeout(()=>{
          if(orc.sounding.length){ const o=[...orc.sounding]; orc.sounding=[]; sendBatch(o,[]); orchidRefreshHighlights(); }
        },gate));
      }
      orc.seqStep=(orc.seqStep+1)%16;
    };
    tick();
    orc.seqTimer=setInterval(tick,stepMs);
  }
  orchidRefreshHighlights();
}
function orchidRetriggerIfActive(){
  if(orc.activeRoot!==null) orchidTrigger(orc.activeRoot);
  else orchidRefreshHighlights();
}
const activePointers=new Map();
const meterDisp={ml:0,mr:0,tl:Array(12).fill(0),tr:Array(12).fill(0)};
const meterTarget={ml:0,mr:0,tl:Array(12).fill(0),tr:Array(12).fill(0)};

function linToMeterPct(lin){
  if(lin<=0.0004) return 0;
  const db=20*Math.log10(lin);
  // Accurate -48 dBFS .. 0 dBFS logarithmic meter curve
  return Math.max(0,Math.min(100,((db+48)/48)*100));
}
function tickMeters(){
  const step=(cur,tgt)=>tgt>cur ? tgt : Math.max(0, cur - 2.6);
  meterDisp.ml=step(meterDisp.ml,meterTarget.ml);
  meterDisp.mr=step(meterDisp.mr,meterTarget.mr);
  const vml=document.getElementById('vu_ml'), vmr=document.getElementById('vu_mr');
  if(vml) vml.style.height=meterDisp.ml.toFixed(1)+'%';
  if(vmr) vmr.style.height=meterDisp.mr.toFixed(1)+'%';
  if(state){
    for(let i=0;i<state.tc;i++){
      meterDisp.tl[i]=step(meterDisp.tl[i],meterTarget.tl[i]);
      meterDisp.tr[i]=step(meterDisp.tr[i],meterTarget.tr[i]);
      const vl=document.getElementById('vu_l_'+i), vr=document.getElementById('vu_r_'+i);
      if(vl) vl.style.height=meterDisp.tl[i].toFixed(1)+'%';
      if(vr) vr.style.height=meterDisp.tr[i].toFixed(1)+'%';
    }
  }
  requestAnimationFrame(tickMeters);
}
requestAnimationFrame(tickMeters);

function apiHeaders(){ return {'X-Fihh-Token':TOKEN}; }
function send(cmd, extra={}){
  const body=new URLSearchParams({cmd,...extra}).toString();
  fetch('/api/cmd',{method:'POST',headers:{'Content-Type':'application/x-www-form-urlencoded','X-Fihh-Token':TOKEN},body,keepalive:true}).catch(()=>{});
}
function sendThrottled(cmd, extra={}){
  const now=performance.now();
  if(now-lastSend>25){ lastSend=now; send(cmd,extra); }
}
function enterFullscreenSplash(){
  document.getElementById('fsSplash').classList.add('hidden');
  toggleFullscreen(true);
}
function toggleFullscreen(forceEnter=false){
  const d=document, el=d.documentElement;
  const isFs=!!(d.fullscreenElement || d.webkitFullscreenElement);
  if(!isFs || forceEnter){
    const req=el.requestFullscreen||el.webkitRequestFullscreen;
    if(req) Promise.resolve(req.call(el)).then(()=>{
      if(screen.orientation && screen.orientation.lock) screen.orientation.lock('landscape').catch(()=>{});
    }).catch(()=>{});
  } else {
    const ex=d.exitFullscreen||d.webkitExitFullscreen;
    if(ex) ex.call(d);
  }
}
function closeModal(){
  document.getElementById('modalRoot').classList.add('hidden');
  document.getElementById('modalRoot').innerHTML='';
}
function setTab(t){
  curTab=t;
  closeModal();
  ['mixer','rack','pedals','synth'].forEach(k=>{
    const cap=k[0].toUpperCase()+k.slice(1);
    document.getElementById('view'+cap).classList.toggle('hidden',k!==t);
    document.getElementById('tab'+cap).classList.toggle('tab-on',k===t);
  });
  if(t==='pedals' && state){
    const inst=state.tracks.find(tr=>tr.role==='INST');
    if(inst && state.tracks[selTrack]?.role!=='INST') selTrack=inst.i;
  }
  if(t!=='synth') orchidReleaseAll();
  send('synth_focus',{t:selTrack,v:t==='synth'?1:0});
  renderAll(true);
}

// === REUSABLE TE VERTICAL FADER ===
function makeVFader(id, lbl, color, minV, maxV, defV, fmt, withTicks, onChange){
  const wrap=document.createElement('div');
  wrap.className='vf-wrap';
  wrap.innerHTML=`
    ${lbl?`<div class="vf-lbl">${lbl}</div>`:''}
    <div class="vf-stage">
      ${withTicks?'<div class="vf-ticks"><span>+6</span><span>0</span><span>-6</span><span>-18</span><span>∞</span></div>':''}
      <div id="${id}" class="vf-track">
        <div class="vf-slot"><div class="vf-fill" style="background:${color}"></div></div>
        <div class="vf-cap"></div>
      </div>
    </div>
    <div id="${id}_v" class="vf-val">${fmt(defV)}</div>`;
  const trk=wrap.querySelector('.vf-track');
  let lastTap=0;
  const applyY=(cy, th)=>{
    const r=trk.getBoundingClientRect();
    const span=Math.max(1, r.height-24);
    const frac=1-Math.max(0,Math.min(1,(cy-r.top-12)/span));
    const val=minV+frac*(maxV-minV);
    setVFaderVal(trk, val, minV, maxV, fmt);
    onChange(val, th);
  };
  trk.addEventListener('pointerdown',e=>{
    e.preventDefault(); trk.setPointerCapture(e.pointerId);
    const now=Date.now();
    if(now-lastTap<280){ setVFaderVal(trk,defV,minV,maxV,fmt); onChange(defV,false); lastTap=0; return; }
    lastTap=now; draggingKey=id; applyY(e.clientY,true);
  });
  trk.addEventListener('pointermove',e=>{ if(draggingKey===id) applyY(e.clientY,true); });
  trk.addEventListener('pointerup',e=>{ if(draggingKey===id){ draggingKey=null; applyY(e.clientY,false); } });
  trk.addEventListener('pointercancel',()=>{ if(draggingKey===id) draggingKey=null; });
  setVFaderVal(trk, defV, minV, maxV, fmt);
  return wrap;
}
function setVFaderVal(trk, val, minV, maxV, fmt){
  if(!trk) return;
  const frac=Math.max(0,Math.min(1,(val-minV)/(maxV-minV)));
  const cap=trk.querySelector('.vf-cap');
  const fill=trk.querySelector('.vf-fill');
  if(cap) cap.style.bottom=`calc(${(frac*100).toFixed(1)}% - ${(frac*24).toFixed(1)}px)`;
  if(fill) fill.style.height=(frac*100).toFixed(1)+'%';
  const vl=document.getElementById(trk.id+'_v');
  if(vl && fmt) vl.textContent=fmt(val);
}

// === REUSABLE TE ROTARY KNOB ===
function polar(cx,cy,r,deg){ const rad=(deg-90)*Math.PI/180; return [cx+r*Math.cos(rad), cy+r*Math.sin(rad)]; }
function arcPath(cx,cy,r,a0,a1){
  const [x0,y0]=polar(cx,cy,r,a0), [x1,y1]=polar(cx,cy,r,a1);
  return `M ${x0.toFixed(1)} ${y0.toFixed(1)} A ${r} ${r} 0 ${(a1-a0)>180?1:0} 1 ${x1.toFixed(1)} ${y1.toFixed(1)}`;
}
function makeKnob(id, lbl, color, size, minV, maxV, defV, onChange){
  const w=document.createElement('div');
  w.className='knob-wrap'; w.id=id;
  const c=size/2, r=size*0.39;
  w.innerHTML=`
    <svg class="knob-svg" width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">
      <path d="${arcPath(c,c,r,225,495)}" fill="none" stroke="rgba(255,255,255,0.16)" stroke-width="3" stroke-linecap="round"/>
      <path class="k-arc" d="${arcPath(c,c,r,225,226)}" fill="none" stroke="${color}" stroke-width="3" stroke-linecap="round"/>
      <circle cx="${c}" cy="${c}" r="${(r*0.72).toFixed(1)}" fill="var(--knob-bg)" stroke="rgba(0,0,0,0.65)" stroke-width="1.2"/>
      <line class="k-ptr" x1="${c}" y1="${c}" x2="${c}" y2="${(c-r*0.56).toFixed(1)}" stroke="#fff" stroke-width="2" stroke-linecap="round"/>
    </svg>
    <div class="knob-lbl">${lbl}</div>`;
  let startY=0, startVal=defV, lastTap=0;
  w.dataset.val=defV;
  w.addEventListener('pointerdown',e=>{
    e.preventDefault(); w.setPointerCapture(e.pointerId);
    const now=Date.now();
    if(now-lastTap<280){ setKnobVal(w,defV,minV,maxV,size); onChange(defV,false); lastTap=0; return; }
    lastTap=now; draggingKey=id; startY=e.clientY; startVal=parseFloat(w.dataset.val||defV);
  });
  w.addEventListener('pointermove',e=>{
    if(draggingKey!==id) return;
    const nv=Math.max(minV,Math.min(maxV,startVal+((startY-e.clientY)/110)*(maxV-minV)));
    setKnobVal(w,nv,minV,maxV,size); onChange(nv,true);
  });
  w.addEventListener('pointerup',()=>{ if(draggingKey===id){ draggingKey=null; onChange(parseFloat(w.dataset.val||defV),false); } });
  w.addEventListener('pointercancel',()=>{ if(draggingKey===id) draggingKey=null; });
  setKnobVal(w,defV,minV,maxV,size);
  return w;
}
function setKnobVal(el, val, minV, maxV, size){
  if(!el) return;
  el.dataset.val=val;
  const frac=Math.max(0,Math.min(1,(val-minV)/(maxV-minV)));
  const c=size/2, r=size*0.39, ang=225+frac*270;
  const arc=el.querySelector('.k-arc');
  if(arc) arc.setAttribute('d', arcPath(c,c,r,225,Math.max(225.5,ang)));
  const ptr=el.querySelector('.k-ptr');
  if(ptr){ const [px,py]=polar(c,c,r*0.58,ang); ptr.setAttribute('x2',px.toFixed(1)); ptr.setAttribute('y2',py.toFixed(1)); }
}

const pctFmt=v=>Math.round(v*100)+'%';
const dbFmt=v=>(v>=0?'+':'')+v.toFixed(1)+'dB';

// === MIXER (INLINE DOUBLE-TAP TO UNLOCK IN TRACK COLOR — NO MODAL!) ===
function toggleStripUnlock(target){
  unlockedStrip=(unlockedStrip===target)?null:target;
  const mixer=document.getElementById('viewMixer');
  if(mixer) mixer.classList.toggle('scroll-locked', unlockedStrip!==null);
  document.querySelectorAll('#viewMixer .strip').forEach(el=>{
    const key=el.dataset.key;
    const isUnl=(String(unlockedStrip)===key);
    el.classList.toggle('unlocked',isUnl);
    el.classList.toggle('locked',!isUnl);
    const h=el.querySelector('.strip-hint');
    if(h) h.textContent=isUnl?'EDIT (2x LOCK)':'2x TAP';
    if(isUnl) el.scrollIntoView({behavior:'smooth',inline:'center',block:'nearest'});
  });
}

function buildMixer(){
  const root=document.getElementById('viewMixer');
  root.innerHTML='';
  const bindDbl=(el, target)=>{
    let last=0;
    el.addEventListener('click',e=>{
      if(e.target.closest('.ms-btn') || e.target.closest('.btn')) return;
      const now=Date.now();
      if(now-last<360){ last=0; toggleStripUnlock(target); } else last=now;
    });
  };
  for(let i=0;i<state.tc;i++){
    const col=TCOLS[i%TCOLS.length];
    const d=document.createElement('div');
    d.className='strip locked';
    d.dataset.key=String(i);
    d.style.setProperty('--tcol',col);
    d.innerHTML=`
      <div class="t-hdr"><span style="color:${col}">T${String(i+1).padStart(2,'0')}</span><span id="role_${i}" class="role">STD</span></div>
      <div id="fslot_${i}" style="flex:1;min-height:0;width:100%;display:flex;align-items:stretch;justify-content:center;gap:4px;">
        <div class="vu-pair">
          <div class="vu-track"><div id="vu_l_${i}" class="vu-fill"></div></div>
          <div class="vu-track"><div id="vu_r_${i}" class="vu-fill"></div></div>
        </div>
      </div>
      <div id="pan_${i}" class="pan-bar"><div class="pan-ctr"></div><div class="pan-ind"></div></div>
      <div class="ms-row">
        <div id="m_${i}" class="ms-btn" onclick="send('mute',{t:${i}})">M</div>
        <div id="s_${i}" class="ms-btn" onclick="send('solo',{t:${i}})">S</div>
        <div id="r_${i}" class="ms-btn" onclick="send('arm',{t:${i}})">R</div>
      </div>
      <div class="strip-hint">2x TAP</div>`;
    const vf=makeVFader('vol_'+i,'',col,0,1.6,1.0,pctFmt,false,(v,th)=>{
      th?sendThrottled('vol',{t:i,v:v.toFixed(3)}):send('vol',{t:i,v:v.toFixed(3)});
    });
    d.querySelector('#fslot_'+i).appendChild(vf);

    const pb=d.querySelector('#pan_'+i);
    let lastPanTap=0;
    const applyPan=(cx,th)=>{
      const r=pb.getBoundingClientRect();
      const pv=Math.max(-1,Math.min(1,((cx-r.left)/r.width)*2-1));
      pb.querySelector('.pan-ind').style.left=((pv+1)*50).toFixed(1)+'%';
      th?sendThrottled('pan',{t:i,v:pv.toFixed(2)}):send('pan',{t:i,v:pv.toFixed(2)});
    };
    pb.addEventListener('pointerdown',e=>{
      e.preventDefault(); pb.setPointerCapture(e.pointerId);
      const now=Date.now();
      if(now-lastPanTap<280){ pb.querySelector('.pan-ind').style.left='50%'; send('pan',{t:i,v:'0'}); lastPanTap=0; return; }
      lastPanTap=now; draggingKey='pan_'+i; applyPan(e.clientX,true);
    });
    pb.addEventListener('pointermove',e=>{ if(draggingKey==='pan_'+i) applyPan(e.clientX,true); });
    pb.addEventListener('pointerup',e=>{ if(draggingKey==='pan_'+i){ draggingKey=null; applyPan(e.clientX,false); } });

    bindDbl(d, i);
    root.appendChild(d);
  }
  const m=document.createElement('div');
  m.className='strip master locked';
  m.dataset.key='master';
  m.style.setProperty('--tcol','var(--accent)');
  m.innerHTML=`
    <div class="t-hdr"><span style="color:var(--accent)">MASTER</span><span style="font-size:7.5px;color:var(--muted);">L R</span></div>
    <div id="fslot_m" style="flex:1;min-height:0;width:100%;display:flex;align-items:stretch;justify-content:center;gap:4px;">
      <div class="vu-pair">
        <div class="vu-track"><div id="vu_ml" class="vu-fill"></div></div>
        <div class="vu-track"><div id="vu_mr" class="vu-fill"></div></div>
      </div>
    </div>
    <button id="btnTape" class="btn" style="width:100%;min-height:28px;padding:4px;" onclick="send('m_tape')">TAPE</button>
    <div class="strip-hint">2x TAP</div>`;
  const mvf=makeVFader('m_gain','','var(--accent)',0,2.0,1.45,pctFmt,false,(v,th)=>{
    th?sendThrottled('m_gain',{v:v.toFixed(3)}):send('m_gain',{v:v.toFixed(3)});
  });
  m.querySelector('#fslot_m').appendChild(mvf);
  bindDbl(m, 'master');
  root.appendChild(m);
}

function buildTrackPicks(){
  ['rackPick','synthPick'].forEach(id=>{
    const el=document.getElementById(id); if(!el) return;
    el.innerHTML='';
    state.tracks.forEach(tr=>{
      const b=document.createElement('div');
      b.className='tpill'+(tr.i===selTrack?' active':'');
      b.innerHTML=`<span>T${String(tr.i+1).padStart(2,'0')}</span><span style="opacity:0.75;font-size:7.5px;">${tr.role}</span>`;
      b.onclick=()=>{
        selTrack=tr.i; builtPedalSig=''; builtSynthMode='';
        document.getElementById('rackCards').dataset.t='';
        document.getElementById('ampBar').dataset.t='';
        document.getElementById('synthTop').dataset.t='';
        if(curTab==='synth') send('synth_focus',{t:selTrack,v:1});
        renderAll(true);
      };
      el.appendChild(b);
    });
  });
  // PEDALS track picker ONLY shows INST tracks!
  const pp=document.getElementById('pedalPick');
  if(pp){
    pp.innerHTML='';
    const instTracks=state.tracks.filter(tr=>tr.role==='INST');
    instTracks.forEach(tr=>{
      const b=document.createElement('div');
      b.className='tpill'+(tr.i===selTrack?' active':'');
      b.innerHTML=`<span>T${String(tr.i+1).padStart(2,'0')}</span><span style="font-size:7.5px;color:var(--mint);">INST</span>`;
      b.onclick=()=>{
        selTrack=tr.i; builtPedalSig='';
        document.getElementById('ampBar').dataset.t='';
        renderAll(true);
      };
      pp.appendChild(b);
    });
  }
}

// === RACK FX ===
function renderRack(){
  const tr=state.tracks[selTrack]||state.tracks[0]; if(!tr) return;
  const c=document.getElementById('rackCards');
  if(c.dataset.t!==String(selTrack)){
    c.dataset.t=String(selTrack); c.innerHTML='';
    const addCard=(title, btnId, btnParam, faders)=>{
      const card=document.createElement('div'); card.className='fx-card';
      card.innerHTML=`<div class="fx-hdr"><span>${title}</span>${btnId?`<button id="${btnId}" class="btn" style="min-height:26px;padding:3px 8px;" onclick="send('fx',{t:selTrack,p:'${btnParam}'})">OFF</button>`:''}</div><div class="fx-faders"></div>`;
      const row=card.querySelector('.fx-faders');
      faders.forEach(([fid,lbl,col,mn,mx,def,param,fmt])=>{
        row.appendChild(makeVFader(fid,lbl,col,mn,mx,def,fmt,false,(v,th)=>{
          th?sendThrottled('fx',{t:selTrack,p:param,v:v.toFixed(3)}):send('fx',{t:selTrack,p:param,v:v.toFixed(3)});
        }));
      });
      c.appendChild(card);
    };
    addCard('3-BAND EQ',null,null,[['fx_eql','LOW','var(--orange)',-12,12,tr.eq[0],'eq_l',dbFmt],['fx_eqm','MID','var(--amber)',-12,12,tr.eq[1],'eq_m',dbFmt],['fx_eqh','HIGH','var(--cyan)',-12,12,tr.eq[2],'eq_h',dbFmt]]);
    addCard('DELAY','fx_dly_b','dly_on',[['fx_dlym','MIX','var(--cyan)',0,1,tr.dly[1],'dly_mix',pctFmt],['fx_dlyf','FDBK','var(--cyan)',0,0.92,tr.dly[2],'dly_fb',pctFmt]]);
    addCard('REVERB','fx_rev_b','rev_on',[['fx_revm','MIX','var(--violet)',0,1,tr.rev[1],'rev_mix',pctFmt],['fx_revd','DECAY','var(--violet)',0.05,0.95,tr.rev[2],'rev_dec',pctFmt]]);
    addCard('CHORUS','fx_chr_b','chr_on',[['fx_chrm','MIX','var(--mint)',0,1,tr.chr[1],'chr_mix',pctFmt],['fx_chrd','DEPTH','var(--mint)',0,1,tr.chr[2],'chr_dep',pctFmt]]);
    addCard('BITCRUSH','fx_chp_b','chp_on',[['fx_chpm','MIX','var(--orange)',0,1,tr.chp[1],'chp_mix',pctFmt],['fx_chpc','CRUSH','var(--orange)',0,1,tr.chp[2],'chp_cr',pctFmt]]);
  }
  const sync=(id,v,mn,mx,fmt)=>{ if(draggingKey!==id) setVFaderVal(document.getElementById(id),v,mn,mx,fmt); };
  sync('fx_eql',tr.eq[0],-12,12,dbFmt); sync('fx_eqm',tr.eq[1],-12,12,dbFmt); sync('fx_eqh',tr.eq[2],-12,12,dbFmt);
  sync('fx_dlym',tr.dly[1],0,1,pctFmt); sync('fx_dlyf',tr.dly[2],0,0.92,pctFmt);
  sync('fx_revm',tr.rev[1],0,1,pctFmt); sync('fx_revd',tr.rev[2],0.05,0.95,pctFmt);
  sync('fx_chrm',tr.chr[1],0,1,pctFmt); sync('fx_chrd',tr.chr[2],0,1,pctFmt);
  sync('fx_chpm',tr.chp[1],0,1,pctFmt); sync('fx_chpc',tr.chp[2],0,1,pctFmt);
  const setB=(id,on,cls)=>{const b=document.getElementById(id); if(b){b.textContent=on?'ON':'OFF'; b.className='btn '+(on?cls:'');}};
  setB('fx_dly_b',tr.dly[0],'on-cyan'); setB('fx_rev_b',tr.rev[0],'on-violet');
  setB('fx_chr_b',tr.chr[0],'on-mint'); setB('fx_chp_b',tr.chp[0],'on-orange');
}

const PITCH_TUNINGS={
  '-12':'E0 OCT DN','-11':'F0 (-11)','-10':'F#0 (-10)','-9':'G0 (-9)','-8':'Ab0 (-8)',
  '-7':'A STD (-7)','-6':'Bb STD (-6)','-5':'B STD (-5)','-4':'C STD (-4)','-3':'C# STD (-3)',
  '-2':'D STD (-2)','-1':'Eb STD (-1)','0':'E STD (0)','1':'F +1','2':'F# CAPO 2',
  '3':'G +3','4':'Ab +4','5':'A CAPO 5','6':'Bb +6','7':'B +7','8':'C +8',
  '9':'C# +9','10':'D +10','11':'Eb +11','12':'E+ OCT UP'
};
const PITCH_QUICK=[
  [0,'E STD (STANDARD)'],[-1,'Eb STD (-1 · HALF STEP)'],[-2,'D STD (-2 · FULL STEP)'],
  [-3,'C# STD (-3 · DOOM / GAZE)'],[-4,'C STD (-4 · QOTSA)'],[-5,'B STD (-5 · BARITONE / MK.GEE)'],
  [-6,'Bb STD (-6 · LOW BARITONE)'],[-7,'A STD (-7 · 7-STRING)'],[-12,'E0 OCTAVE DOWN (-12)'],
  [2,'F# CAPO 2 (+2)'],[5,'A CAPO 5 (+5)'],[12,'E+ OCTAVE UP (+12)']
];
function pitchSt(norm){ return Math.round(Math.max(0,Math.min(1,norm))*24)-12; }
function pitchNorm(st){ return (Math.max(-12,Math.min(12,st))+12)/24; }
function stepPitchTuning(delta){
  const tr=state?.tracks?.[selTrack]; if(!tr) return;
  const cur=pitchSt(tr.amp.pedals.pitch[1]);
  const nxt=Math.max(-12,Math.min(12,cur+delta));
  send('pedal_knob',{t:selTrack,p:'pitch',k:0,v:pitchNorm(nxt).toFixed(4)});
}
function openPitchTuningModal(){
  const tr=state?.tracks?.[selTrack]; if(!tr) return;
  const cur=pitchSt(tr.amp.pedals.pitch[1]);
  const mr=document.getElementById('modalRoot');
  mr.classList.remove('hidden');
  mr.innerHTML=`<div class="modal-card" style="width:76vw;">
    <div class="modal-hdr"><span>DROP PITCH · GUITAR TUNINGS</span><button class="btn" onclick="closeModal()">CLOSE</button></div>
    <div id="pitchTuneGrid" class="pick-grid"></div>
  </div>`;
  const g=document.getElementById('pitchTuneGrid');
  PITCH_QUICK.forEach(([st,lbl])=>{
    const b=document.createElement('button');
    b.className='pick-item'+(cur===st?' sel':'');
    b.innerHTML=`<div style="font-size:10.5px;font-weight:700;">${lbl}</div>`;
    b.onclick=()=>{ send('pedal_knob',{t:selTrack,p:'pitch',k:0,v:pitchNorm(st).toFixed(4)}); closeModal(); };
    g.appendChild(b);
  });
}

// === PEDALBOARD (INST TRACKS ONLY + PRESET CAROUSEL/SEARCH + REORDERABLE PEDALS) ===
function openAmpPresetModal(){
  if(!catalog || !catalog.amps) return;
  const tr=state.tracks[selTrack]; if(!tr) return;
  const mr=document.getElementById('modalRoot');
  mr.classList.remove('hidden');
  mr.innerHTML=`<div class="modal-card" style="width:82vw;">
    <div class="modal-hdr"><span>AMP PRESETS (${catalog.amps.length})</span><button class="btn" onclick="closeModal()">CLOSE</button></div>
    <input id="ampQ" class="search-in" placeholder="Search song, band, style..." oninput="filterAmps(this.value)">
    <div id="ampList" class="pick-grid"></div>
  </div>`;
  window.filterAmps=(q)=>{
    const ql=(q||'').toLowerCase().trim();
    const list=document.getElementById('ampList'); list.innerHTML='';
    catalog.amps.filter(a=>!ql || a.n.toLowerCase().includes(ql) || a.c.toLowerCase().includes(ql)).forEach(a=>{
      const b=document.createElement('button');
      b.className='pick-item'+(tr.amp.pidx===a.i?' sel':'');
      b.innerHTML=`<div style="font-size:8px;color:var(--cyan);">${a.c}</div><div style="font-size:10.5px;font-weight:700;">${String(a.i+1).padStart(2,'0')} ${a.n}</div>`;
      b.onclick=()=>{ send('amp',{t:selTrack,p:'preset_set',v:a.i}); builtPedalSig=''; closeModal(); };
      list.appendChild(b);
    });
  };
  window.filterAmps('');
}

function renderPedals(){
  const instTracks=state.tracks.filter(tr=>tr.role==='INST');
  const bar=document.getElementById('ampBar');
  const grid=document.getElementById('pedalGrid');
  if(instTracks.length===0){
    bar.classList.add('hidden');
    builtPedalSig='EMPTY';
    grid.innerHTML=`<div class="empty-inst">
      <div style="font-size:12px;font-weight:700;color:var(--amber);">NO INST TRACKS</div>
      <button class="btn on-orange" onclick="send('set_role_inst',{t:0});selTrack=0;builtPedalSig='';">SET T01 TO INST</button>
    </div>`;
    return;
  }
  bar.classList.remove('hidden');
  if(state.tracks[selTrack]?.role!=='INST') selTrack=instTracks[0].i;
  const tr=state.tracks[selTrack]; if(!tr) return;
  const a=tr.amp;
  if(bar.dataset.t!==String(selTrack)){
    bar.dataset.t=String(selTrack);
    bar.innerHTML=`
      <button id="ampOnB" class="btn" onclick="send('amp',{t:selTrack,p:'on'})">AMP</button>
      <button class="btn" onclick="send('amp',{t:selTrack,p:'preset_step',v:-1})">&lt;</button>
      <button id="ampNameB" class="btn" style="color:var(--amber);" onclick="openAmpPresetModal()"></button>
      <button class="btn" onclick="send('amp',{t:selTrack,p:'preset_step',v:1})">&gt;</button>
      <button id="ampMuteB" class="btn" onclick="send('amp',{t:selTrack,p:'mute'})">LIVE</button>
      <div id="ampKnobsRow" class="amp-knobs-row"></div>`;
    const kr=bar.querySelector('#ampKnobsRow');
    [['g','GAIN','var(--orange)',1,0.5],['b','BASS','var(--cyan)',1,0.5],['m','MID','var(--amber)',1,0.5],
     ['t','TREB','var(--mint)',1,0.5],['p','PRES','var(--violet)',1,0.5],['mv','MSTR','var(--coral)',1.5,0.8]].forEach(([k,lbl,col,mx,def])=>{
      kr.appendChild(makeKnob('ak_'+k,lbl,col,34,0,mx,def,(v,th)=>{
        th?sendThrottled('amp',{t:selTrack,p:k,v:v.toFixed(3)}):send('amp',{t:selTrack,p:k,v:v.toFixed(3)});
      }));
    });
  }
  const onB=document.getElementById('ampOnB');
  if(onB){ onB.textContent=a.on?'AMP ON':'AMP OFF'; onB.className='btn '+(a.on?'on-orange':''); }
  const nm=document.getElementById('ampNameB');
  if(nm) nm.textContent=`${String(a.pidx+1).padStart(2,'0')} ${a.pname} ▾`;
  const mb=document.getElementById('ampMuteB');
  if(mb){ mb.textContent=a.mute?'MUTE':'LIVE'; mb.className='btn '+(a.mute?'on-coral':'on-mint'); }
  [['g',1],['b',1],['m',1],['t',1],['p',1],['mv',1.5]].forEach(([k,mx])=>{
    if(draggingKey!=='ak_'+k) setKnobVal(document.getElementById('ak_'+k),a[k],0,mx,34);
  });

  const sig=selTrack+':'+a.chain.join(',');
  if(sig!==builtPedalSig){
    builtPedalSig=sig;
    grid.innerHTML='';
    a.chain.forEach((pid, slotIdx)=>{
      if(slotIdx>0){
        const cab=document.createElement('div'); cab.className='cable';
        cab.innerHTML=`<svg viewBox="0 0 14 28"><rect x="0" y="9" width="3" height="9" rx="1" fill="#9aa0ac"/><rect x="11" y="9" width="3" height="9" rx="1" fill="#9aa0ac"/><path d="M 2 13.5 Q 7 18.5 12 13.5" fill="none" stroke="#101216" stroke-width="3.2"/><path d="M 2 13.5 Q 7 18.5 12 13.5" fill="none" stroke="#484e5a" stroke-width="1.5"/></svg>`;
        grid.appendChild(cab);
      }
      if(pid==='amp'){
        const ampNode=document.createElement('div');
        ampNode.className='pedal'; ampNode.style.minWidth='82px'; ampNode.style.width='82px'; ampNode.style.background='#1d2028'; ampNode.style.borderColor='var(--orange)';
        ampNode.innerHTML=`
          <div class="p-bar">
            ${slotIdx>0?`<button class="pmv" onclick="send('pedal_swap',{t:selTrack,k:${slotIdx},v:${slotIdx-1}})">&lt;</button>`:'<span></span>'}
            ${slotIdx+1<a.chain.length?`<button class="pmv" onclick="send('pedal_swap',{t:selTrack,k:${slotIdx},v:${slotIdx+1}})">&gt;</button>`:'<span></span>'}
          </div>
          <div style="text-align:center;"><div style="font-size:11px;font-weight:700;color:var(--orange);">AMP</div><div style="font-size:8px;color:var(--cyan);">&amp; CAB</div></div>
          <div style="font-size:7.5px;text-align:center;color:var(--muted);">FX LOOP</div>`;
        grid.appendChild(ampNode);
        return;
      }
      const meta=PEDAL_META[pid]; if(!meta) return;
      const card=document.createElement('div');
      card.id='ped_'+pid;
      card.className='pedal'+(meta.lt?' light-txt':'')+(meta.w?' wide':'')+(meta.rd?' round':'');
      card.style.background=meta.bg;
      let bandStyle='';
      if(meta.st===3) bandStyle='background:#c4202e;color:#fff;';
      else if(meta.st===4) bandStyle='background:rgba(20,28,34,0.72);border-top:1px dashed rgba(130,225,210,0.45);border-bottom:1px dashed rgba(130,225,210,0.45);';
      else if(meta.st===6) bandStyle='background:#0e1812;border:1px solid #40a860;';
      else if(meta.st===7) bandStyle='border:1px solid rgba(255,255,255,0.75);';
      card.innerHTML=`
        <div class="p-bar">
          ${slotIdx>0?`<button class="pmv" onclick="send('pedal_swap',{t:selTrack,k:${slotIdx},v:${slotIdx-1}})">&lt;</button>`:'<span style="width:22px;"></span>'}
          <div class="p-led"></div>
          ${slotIdx+1<a.chain.length?`<button class="pmv" onclick="send('pedal_swap',{t:selTrack,k:${slotIdx},v:${slotIdx+1}})">&gt;</button>`:'<span style="width:22px;"></span>'}
        </div>
        <div class="p-band" style="${bandStyle}">
          <div class="p-title">${meta.n}</div>
          ${meta.st===8?`<div style="display:flex;align-items:center;justify-content:space-between;gap:3px;background:#0e0f13;border:1px solid #ff6c6c;border-radius:4px;padding:2px 3px;margin-top:2px;">
            <button class="pmv" style="width:20px;height:18px;" onclick="stepPitchTuning(-1)">-</button>
            <button id="pitchTuneBtn" style="flex:1;background:transparent;border:none;color:#ffc678;font-family:inherit;font-size:8.5px;font-weight:700;cursor:pointer;white-space:nowrap;" onclick="openPitchTuningModal()">E STD (0)</button>
            <button class="pmv" style="width:20px;height:18px;" onclick="stepPitchTuning(1)">+</button>
          </div>`:`<div class="p-sub">${meta.sub}</div>`}
        </div>
        <div class="p-knobs"></div>
        <button class="stomp ${meta.st===1?'treadle':''}" onclick="send('pedal_toggle',{t:selTrack,p:'${pid}'})">
          ${meta.st===1?'':'<span class="stomp-btn"></span>'}<span>${meta.st===1?'BOSS':'STOMP'}</span>
        </button>`;
      const pkRow=card.querySelector('.p-knobs');
      meta.k.forEach((kn,ki)=>{
        pkRow.appendChild(makeKnob(`pk_${pid}_${ki}`,kn,meta.ac,34,0,1,0.5,(v,th)=>{
          th?sendThrottled('pedal_knob',{t:selTrack,p:pid,k:ki,v:v.toFixed(3)}):send('pedal_knob',{t:selTrack,p:pid,k:ki,v:v.toFixed(3)});
        }));
      });
      grid.appendChild(card);
    });
  }
  a.chain.forEach(pid=>{
    if(pid==='amp') return;
    const vals=a.pedals[pid]; if(!vals) return;
    const card=document.getElementById('ped_'+pid);
    if(card){
      card.classList.toggle('on',!!vals[0]);
      card.classList.toggle('off',!vals[0]);
      for(let ki=0;ki<3;ki++){
        const kid=`pk_${pid}_${ki}`;
        if(draggingKey!==kid) setKnobVal(document.getElementById(kid),vals[ki+1],0,1,34);
      }
      if(pid==='pitch'){
        const tb=document.getElementById('pitchTuneBtn');
        if(tb) tb.textContent=PITCH_TUNINGS[String(pitchSt(vals[1]))]||'E STD (0)';
      }
    }
  });
}

// === SYNTH INSTRUMENT & PRESET PICKERS ===
function openSynthInstrumentModal(){
  if(!catalog || !catalog.synths) return;
  const tr=state.tracks[selTrack]; if(!tr) return;
  const mr=document.getElementById('modalRoot');
  mr.classList.remove('hidden');
  mr.innerHTML=`<div class="modal-card" style="width:82vw;">
    <div class="modal-hdr"><span>INSTRUMENTS (${catalog.synths.length} SYNTHS)</span><button class="btn" onclick="closeModal()">CLOSE</button></div>
    <div id="synInstGrid" class="pick-grid"></div>
  </div>`;
  const g=document.getElementById('synInstGrid');
  catalog.synths.forEach(sy=>{
    const b=document.createElement('button');
    b.className='pick-item'+(tr.syn.eng===sy.i?' sel':'');
    b.innerHTML=`<div style="font-size:8px;color:var(--cyan);">${sy.c}</div><div style="font-size:11px;font-weight:700;">${sy.n}</div>`;
    b.onclick=()=>{ orchidReleaseAll(); send('synth_set_eng',{t:selTrack,v:sy.i}); builtSynthMode=''; closeModal(); };
    g.appendChild(b);
  });
}
function openSynthPresetModal(){
  if(!catalog || !catalog.synths) return;
  const tr=state.tracks[selTrack]; if(!tr) return;
  const engObj=catalog.synths[tr.syn.eng]; if(!engObj) return;
  const mr=document.getElementById('modalRoot');
  mr.classList.remove('hidden');
  mr.innerHTML=`<div class="modal-card" style="width:82vw;">
    <div class="modal-hdr"><span>${engObj.n} PRESETS</span><button class="btn" onclick="closeModal()">CLOSE</button></div>
    <div id="synPreGrid" class="pick-grid"></div>
  </div>`;
  const g=document.getElementById('synPreGrid');
  engObj.p.forEach((pn,pi)=>{
    const b=document.createElement('button');
    b.className='pick-item'+(tr.syn.pidx===pi?' sel':'');
    b.innerHTML=`<div style="font-size:10.5px;font-weight:700;">${String(pi+1).padStart(2,'0')} ${pn}</div>`;
    b.onclick=()=>{ send('synth_set_preset',{t:selTrack,v:pi}); closeModal(); };
    g.appendChild(b);
  });
}

// === LIVE SYNTHS (OMNICHORD + OP-1 + PIANO + ORCHID HARDWARE MODE) ===
function renderSynth(){
  const tr=state.tracks[selTrack]||state.tracks[0]; if(!tr || !tr.syn) return;
  const sy=tr.syn;
  const supportsOrchid=!sy.strum && !sy.op1;
  const orchidActive=supportsOrchid && orc.on;
  const top=document.getElementById('synthTop');
  if(top.dataset.t!==String(selTrack)){
    top.dataset.t=String(selTrack);
    top.innerHTML=`
      <button id="synEngB" class="btn on-cyan" onclick="openSynthInstrumentModal()"></button>
      <button class="btn" onclick="send('synth_preset',{t:selTrack,v:-1})">&lt;</button>
      <button id="synPreB" class="btn" style="color:var(--amber);" onclick="openSynthPresetModal()"></button>
      <button class="btn" onclick="send('synth_preset',{t:selTrack,v:1})">&gt;</button>
      <button id="synOrcB" class="btn" onclick="toggleRemoteOrchid()">ORCHID</button>
      <button id="synMonoB" class="btn hidden" onclick="send('synth_param',{t:selTrack,p:'mono'})">POLY</button>
      <button class="btn" onclick="synthOctave=Math.max(2,synthOctave-1);builtSynthMode='';renderSynth();">OCT-</button>
      <span id="synOctL" style="font-size:10px;color:var(--muted);">C4</span>
      <button class="btn" onclick="synthOctave=Math.min(6,synthOctave+1);builtSynthMode='';renderSynth();">OCT+</button>
      <button id="synSusB" class="btn" onclick="send('synth_param',{t:selTrack,p:'sus'})">SUS</button>
      <div id="synKnobs" style="display:flex;gap:8px;margin-left:auto;"></div>`;
    const sk=top.querySelector('#synKnobs');
    sk.appendChild(makeKnob('sk_vol','VOL','var(--mint)',32,0,1.2,0.8,(v,th)=>{
      th?sendThrottled('synth_param',{t:selTrack,p:'vol',v:v.toFixed(3)}):send('synth_param',{t:selTrack,p:'vol',v:v.toFixed(3)});
    }));
    sk.appendChild(makeKnob('sk_col','COLOR','var(--cyan)',32,0,1.0,0.5,(v,th)=>{
      th?sendThrottled('synth_param',{t:selTrack,p:'col',v:v.toFixed(3)}):send('synth_param',{t:selTrack,p:'col',v:v.toFixed(3)});
    }));
  }
  document.getElementById('synEngB').textContent=sy.ename+' ▾';
  document.getElementById('synPreB').textContent=sy.pname+' ▾';
  document.getElementById('synOctL').textContent='C'+synthOctave;
  const ob=document.getElementById('synOrcB');
  if(ob){
    ob.classList.toggle('hidden',!supportsOrchid);
    ob.className='btn'+(supportsOrchid?'':' hidden')+(orchidActive?' on-orange':'');
  }
  const mb=document.getElementById('synMonoB');
  if(mb){
    mb.classList.toggle('hidden',!sy.has_mod);
    mb.textContent=sy.mono?'MONO':'POLY';
    mb.className='btn'+(sy.has_mod?'':' hidden')+(sy.mono?' on-amber':'');
  }
  const sb=document.getElementById('synSusB');
  if(sb) sb.className='btn '+(sy.sus?'on-amber':'');
  if(draggingKey!=='sk_vol') setKnobVal(document.getElementById('sk_vol'),sy.vol,0,1.2,32);
  if(draggingKey!=='sk_col') setKnobVal(document.getElementById('sk_col'),sy.col,0,1.0,32);

  const modeKey=(sy.strum?'omni':(orchidActive?'orchid':'piano'))+':'+synthOctave;
  if(modeKey!==builtSynthMode){
    if(builtSynthMode.startsWith('orchid') && !modeKey.startsWith('orchid')) orchidReleaseAll();
    builtSynthMode=modeKey;
    const play=document.getElementById('synthPlay');
    play.innerHTML='';
    if(sy.strum){
      const left=document.createElement('div');
      left.className='omni-chords';
      left.innerHTML=`<div class="omni-q">
        <button id="oq0" class="btn ${omniQuality===0?'on-orange':''}" onclick="setOmniQ(0)">MAJ</button>
        <button id="oq1" class="btn ${omniQuality===1?'on-orange':''}" onclick="setOmniQ(1)">MIN</button>
        <button id="oq2" class="btn ${omniQuality===2?'on-orange':''}" onclick="setOmniQ(2)">7TH</button>
      </div><div class="omni-grid"></div>`;
      const g=left.querySelector('.omni-grid');
      const chordPtrs=new Map(); // pointerId -> {midi, el}
      NOTES.forEach((n,idx)=>{
        const b=document.createElement('div');
        b.className='cbtn';
        b.id='oc_'+idx; b.textContent=n;
        const midi=60+idx; // Exact C4..B4 pitch matching PC Omnichord!
        b.addEventListener('pointerdown',e=>{
          e.preventDefault();
          try{b.setPointerCapture(e.pointerId);}catch(_){}
          omniRoot=midi; omniLatched=true;
          chordPtrs.set(e.pointerId,{midi,el:b});
          b.classList.add('held');
          send('chord',{t:selTrack,v:midi,k:omniQuality,p:'1'});
        });
        const rel=e=>{
          const cur=chordPtrs.get(e.pointerId);
          if(!cur) return;
          chordPtrs.delete(e.pointerId);
          cur.el.classList.remove('held');
          if(chordPtrs.size===0){
            omniLatched=false;
            send('chord',{t:selTrack,v:cur.midi,k:omniQuality,p:'0'});
          } else {
            const last=[...chordPtrs.values()].pop();
            omniRoot=last.midi;
            send('chord',{t:selTrack,v:last.midi,k:omniQuality,p:'1'});
          }
        };
        b.addEventListener('pointerup',rel);
        b.addEventListener('pointercancel',rel);
        g.appendChild(b);
      });
      const sp=document.createElement('div');
      sp.className='strumplate';
      const wires=[];
      for(let s=15;s>=0;s--){
        const w=document.createElement('div');
        w.className='s-wire'; sp.appendChild(w); wires.push(w);
      }
      const strumPtrs=new Map(); // pointerId -> last string index (works on iOS Safari + Android!)
      const hitAt=(pid, cy)=>{
        const r=sp.getBoundingClientRect();
        const norm=1-Math.max(0,Math.min(0.999,(cy-r.top)/r.height));
        const idx=Math.floor(norm*16);
        if(strumPtrs.get(pid)!==idx){
          strumPtrs.set(pid,idx);
          send('strum',{t:selTrack,v:idx});
          const el=wires[15-idx];
          if(el){ el.classList.add('lit'); setTimeout(()=>el.classList.remove('lit'),140); }
        }
      };
      sp.addEventListener('pointerdown',e=>{ e.preventDefault(); sp.setPointerCapture(e.pointerId); strumPtrs.set(e.pointerId,-1); hitAt(e.pointerId,e.clientY); });
      sp.addEventListener('pointermove',e=>{ if(strumPtrs.has(e.pointerId)) hitAt(e.pointerId,e.clientY); });
      const endS=e=>{ strumPtrs.delete(e.pointerId); };
      sp.addEventListener('pointerup',endS); sp.addEventListener('pointercancel',endS);
      play.appendChild(left); play.appendChild(sp);
    } else if(orchidActive){
      // === FULL ORCHID HARDWARE TOUCH CONSOLE + 13-KEY PIANO ===
      const left=document.createElement('div');
      left.className='orc-left';
      left.innerHTML=`
        <div class="orc-oled">
          <div>
            <div id="orcChordLbl" class="orc-chord">${orchidChordName((synthOctave+1)*12)}</div>
            <div id="orcMetaLbl" class="orc-meta">${ORCHID_VOICINGS[orc.voicing]} · ${ORCHID_MODES[orc.mode]}</div>
          </div>
          <div style="display:flex;gap:4px;">
            <button id="orcBassB" class="btn ${orc.bassOn?'on-amber':''}" style="min-height:28px;padding:4px 8px;" onclick="orcToggleBass()">BASS</button>
            <button id="orcHoldB" class="btn ${orc.hold?'on-mint':''}" style="min-height:28px;padding:4px 8px;" onclick="orcToggleHold()">HOLD</button>
          </div>
        </div>
        <div id="orcGrid" class="orc-grid"></div>
        <div class="orc-row">
          <button class="btn" onclick="orcStepVoicing(-1)">&lt; VOICE</button>
          <button class="btn" onclick="orcStepVoicing(1)">VOICE &gt;</button>
          <button class="btn" onclick="orcClearExt()">CLR EXT</button>
        </div>
        <div id="orcModes" class="orc-modes"></div>
        <div id="orcSub" class="orc-sub"></div>`;
      play.appendChild(left);
      renderOrchidControls();

      // Right: Authentic 13-key Orchid Piano (C..C+1)
      const piano=document.createElement('div');
      piano.className='piano orchid-kb';
      const baseMidi=(synthOctave+1)*12;
      const whiteSemi=[0,2,4,5,7,9,11,12];
      const blackDefs=[[1,0.68],[3,1.72],[6,3.68],[8,4.70],[10,5.74]];
      orc.keyEls=new Map();
      whiteSemi.forEach(semi=>{
        const m=baseMidi+semi;
        const k=document.createElement('div');
        k.className='wkey'; k.dataset.m=m;
        k.textContent=NOTES[semi%12]+(synthOctave+Math.floor(semi/12));
        piano.appendChild(k); orc.keyEls.set(m,k);
      });
      blackDefs.forEach(([semi,pos])=>{
        const m=baseMidi+semi;
        const k=document.createElement('div');
        k.className='bkey'; k.dataset.m=m;
        k.style.left=(pos/8*100).toFixed(2)+'%';
        piano.appendChild(k); orc.keyEls.set(m,k);
      });
      const noteAt=(x,y)=>{
        const el=document.elementFromPoint(x,y)?.closest('[data-m]');
        return el?parseInt(el.dataset.m,10):null;
      };
      const orcPtrs=new Map();
      const setPtr=(pid,m)=>{
        if(m===null){
          orcPtrs.delete(pid);
          if(orcPtrs.size===0){
            if(!orc.hold) orchidReleaseAll();
          } else {
            const last=[...orcPtrs.values()].pop();
            if(last!==orc.activeRoot) orchidTrigger(last);
          }
          return;
        }
        if(orcPtrs.get(pid)===m) return;
        orcPtrs.set(pid,m);
        if(orc.activeRoot!==m) orchidTrigger(m);
      };
      piano.addEventListener('pointerdown',e=>{ e.preventDefault(); try{piano.setPointerCapture(e.pointerId);}catch(_){} setPtr(e.pointerId,noteAt(e.clientX,e.clientY)); });
      piano.addEventListener('pointermove',e=>{ if(orcPtrs.has(e.pointerId)){ const m=noteAt(e.clientX,e.clientY); if(m!==null) setPtr(e.pointerId,m); } });
      const up=e=>{ setPtr(e.pointerId,null); };
      piano.addEventListener('pointerup',up); piano.addEventListener('pointercancel',up);
      play.appendChild(piano);
      orchidRefreshHighlights();
    } else {
      const piano=document.createElement('div');
      piano.className='piano';
      const baseMidi=(synthOctave+1)*12;
      const whiteSemi=[0,2,4,5,7,9,11,12,14,16,17,19,21,23];
      const blackDefs=[[1,0.68],[3,1.72],[6,3.68],[8,4.70],[10,5.74],[13,7.68],[15,8.72],[18,10.68],[20,11.70],[22,12.74]];
      const keyEls=new Map();
      whiteSemi.forEach(semi=>{
        const m=baseMidi+semi;
        const k=document.createElement('div');
        k.className='wkey'; k.dataset.m=m;
        k.textContent=NOTES[semi%12]+(synthOctave+Math.floor(semi/12));
        piano.appendChild(k); keyEls.set(m,k);
      });
      blackDefs.forEach(([semi,pos])=>{
        const m=baseMidi+semi;
        const k=document.createElement('div');
        k.className='bkey'; k.dataset.m=m;
        k.style.left=(pos/14*100).toFixed(2)+'%';
        piano.appendChild(k); keyEls.set(m,k);
      });
      const noteAt=(x,y)=>{
        const el=document.elementFromPoint(x,y)?.closest('[data-m]');
        return el?parseInt(el.dataset.m,10):null;
      };
      const press=(pid,m)=>{
        const prev=activePointers.get(pid);
        if(prev===m) return;
        if(prev!==undefined){
          activePointers.delete(pid);
          if(![...activePointers.values()].includes(prev)){
            send('note_off',{t:selTrack,v:prev});
            keyEls.get(prev)?.classList.remove('down');
          }
        }
        if(m!==null){
          activePointers.set(pid,m);
          send('note_on',{t:selTrack,v:m});
          keyEls.get(m)?.classList.add('down');
        }
      };
      piano.addEventListener('pointerdown',e=>{ e.preventDefault(); try{piano.setPointerCapture(e.pointerId);}catch(_){} press(e.pointerId,noteAt(e.clientX,e.clientY)); });
      piano.addEventListener('pointermove',e=>{ if(activePointers.has(e.pointerId)) press(e.pointerId,noteAt(e.clientX,e.clientY)); });
      const up=e=>{ press(e.pointerId,null); };
      piano.addEventListener('pointerup',up); piano.addEventListener('pointercancel',up);
      play.appendChild(piano);
    }
  }
}
window.toggleRemoteOrchid=()=>{
  if(orc.on) orchidReleaseAll();
  orc.on=!orc.on;
  builtSynthMode='';
  renderSynth();
};
window.orcToggleBass=()=>{
  orc.bassOn=!orc.bassOn;
  const b=document.getElementById('orcBassB');
  if(b) b.className='btn '+(orc.bassOn?'on-amber':'');
  orchidRetriggerIfActive();
};
window.orcToggleHold=()=>{
  orc.hold=!orc.hold;
  const b=document.getElementById('orcHoldB');
  if(b) b.className='btn '+(orc.hold?'on-mint':'');
  if(!orc.hold) orchidReleaseAll();
};
window.orcStepVoicing=d=>{
  orc.voicing=(orc.voicing+d+9)%9;
  orchidRetriggerIfActive();
};
window.orcClearExt=()=>{
  orc.base=-1;
  orc.ext=[false,false,false,false];
  renderOrchidControls();
  orchidRetriggerIfActive();
};
function renderOrchidControls(){
  const g=document.getElementById('orcGrid');
  if(g){
    g.innerHTML='';
    ['DIM','MIN','MAJ','SUS'].forEach((lbl,idx)=>{
      const b=document.createElement('button');
      b.className='obtn'+(orc.base===idx?' type-on':'');
      b.textContent=lbl;
      b.addEventListener('pointerdown',e=>{ e.preventDefault(); orc.base=(orc.base===idx?-1:idx); renderOrchidControls(); orchidRetriggerIfActive(); });
      g.appendChild(b);
    });
    ['6','7','MAJ7','9'].forEach((lbl,idx)=>{
      const b=document.createElement('button');
      b.className='obtn'+(orc.ext[idx]?' ext-on':'');
      b.textContent=lbl;
      b.addEventListener('pointerdown',e=>{ e.preventDefault(); orc.ext[idx]=!orc.ext[idx]; renderOrchidControls(); orchidRetriggerIfActive(); });
      g.appendChild(b);
    });
  }
  const ms=document.getElementById('orcModes');
  if(ms){
    ms.innerHTML='';
    ORCHID_MODES.forEach((m,idx)=>{
      const b=document.createElement('button');
      b.className='btn'+(orc.mode===idx?' on-mint':'');
      b.textContent=m;
      b.onclick=()=>{ orc.mode=idx; renderOrchidControls(); orchidRetriggerIfActive(); };
      ms.appendChild(b);
    });
  }
  const sub=document.getElementById('orcSub');
  if(sub){
    if(orc.mode===0){
      sub.innerHTML='<span style="font-size:9px;color:var(--muted);letter-spacing:0.4px;">HOLD CHORD MATRIX + PLAY 13-KEY PIANO</span>';
    } else if(orc.mode===1||orc.mode===2||orc.mode===4){
      const lbl=orc.mode===1?'STRUM':orc.mode===2?'SLOP':'SPEED';
      sub.innerHTML=`<span style="font-size:9px;font-weight:700;color:var(--mint);">${lbl}</span><input class="orc-range" type="range" min="0" max="100" value="${Math.round(orc.amount*100)}" oninput="orc.amount=this.value/100;document.getElementById('orcAmtV').textContent=this.value+'%';"><span id="orcAmtV" style="font-size:9px;width:30px;text-align:right;">${Math.round(orc.amount*100)}%</span>`;
    } else if(orc.mode===3){
      sub.innerHTML=`<button class="btn on-cyan" style="min-height:24px;padding:3px 8px;font-size:9px;" onclick="orc.arpDir=(orc.arpDir+1)%4;renderOrchidControls();">${ORCHID_ARP_DIRS[orc.arpDir]}</button><button class="btn on-amber" style="min-height:24px;padding:3px 8px;font-size:9px;" onclick="orc.divIdx=(orc.divIdx+1)%4;renderOrchidControls();orchidRetriggerIfActive();">${ORCHID_DIVS[orc.divIdx][0]}</button><span style="font-size:9px;color:var(--muted);margin-left:auto;">${Math.round(state?.bpm||120)} BPM</span>`;
    } else {
      sub.innerHTML=`<button class="btn on-violet" style="min-height:24px;padding:3px 8px;font-size:9px;" onclick="orc.patIdx=(orc.patIdx+1)%4;renderOrchidControls();">${ORCHID_PATS[orc.patIdx][0]}</button><span style="font-size:8.5px;color:var(--muted);">GATE</span><input class="orc-range" type="range" min="0" max="100" value="${Math.round(orc.amount*100)}" oninput="orc.amount=this.value/100;">`;
    }
  }
}
window.setOmniQ=q=>{
  omniQuality=q;
  [0,1,2].forEach(i=>{ const b=document.getElementById('oq'+i); if(b) b.className='btn '+(i===q?'on-orange':''); });
  if(omniLatched) send('chord',{t:selTrack,v:omniRoot,k:omniQuality,p:'1'});
};
window.stopOmniChord=()=>{
  omniLatched=false;
  document.querySelectorAll('.cbtn').forEach(x=>x.classList.remove('held'));
  send('chord',{t:selTrack,v:omniRoot,k:omniQuality,p:'0'});
};

function renderAll(force=false){
  if(!state) return;
  const thName=THEMES[state.theme]||THEMES[0];
  if(document.documentElement.getAttribute('data-theme')!==thName){
    document.documentElement.setAttribute('data-theme',thName);
  }
  document.getElementById('bpmBadge').textContent=Math.round(state.bpm)+' BPM';
  const bp=document.getElementById('bPlay');
  bp.textContent=state.play?'STOP':'PLAY';
  bp.className='btn '+(state.play?'on-mint':'');
  document.getElementById('bRec').className='btn '+(state.rec?'on-coral':'');
  document.getElementById('bMon').className='btn '+(state.mon?'on-amber':'');
  document.getElementById('bMtr').className='btn '+(state.mtr?'on-cyan':'');
  document.getElementById('bLoop').className='btn '+(state.loop?'on-cyan':'');

  // Feed accurate stereo L/R dBFS targets to 60fps meter animation loop
  meterTarget.ml=linToMeterPct(state.ml ?? state.m_peak);
  meterTarget.mr=linToMeterPct(state.mr ?? state.m_peak);
  state.tracks.forEach(tr=>{
    meterTarget.tl[tr.i]=linToMeterPct(tr.pl ?? tr.pk);
    meterTarget.tr[tr.i]=linToMeterPct(tr.pr ?? tr.pk);
  });

  if(state.tc!==builtTrackCount){ builtTrackCount=state.tc; buildMixer(); buildTrackPicks(); }
  else if(force){ buildTrackPicks(); }

  if(curTab==='mixer'){
    state.tracks.forEach(tr=>{
      const i=tr.i;
      const r=document.getElementById('role_'+i); if(r) r.textContent=tr.role;
      if(draggingKey!=='vol_'+i) setVFaderVal(document.getElementById('vol_'+i),tr.vol,0,1.6,pctFmt);
      if(draggingKey!=='pan_'+i){
        const pi=document.querySelector(`#pan_${i} .pan-ind`);
        if(pi) pi.style.left=((tr.pan+1)*50).toFixed(1)+'%';
      }
      document.getElementById('m_'+i).className='ms-btn'+(tr.m?' m-on':'');
      document.getElementById('s_'+i).className='ms-btn'+(tr.s?' s-on':'');
      document.getElementById('r_'+i).className='ms-btn'+(state.armed===i?' r-on':'');
    });
    if(draggingKey!=='m_gain') setVFaderVal(document.getElementById('m_gain'),state.m_gain,0,2.0,pctFmt);
    const bt=document.getElementById('btnTape');
    if(bt) bt.className='btn '+(state.m_tape?'on-orange':'');
  } else if(curTab==='rack'){
    renderRack();
  } else if(curTab==='pedals'){
    renderPedals();
  } else if(curTab==='synth'){
    renderSynth();
  }
}

async function loadCatalog(){
  try{
    const res=await fetch('/api/presets',{headers:apiHeaders(),cache:'no-store'});
    if(res.ok) catalog=await res.json();
  }catch(_){}
}
async function poll(){
  try{
    const res=await fetch('/api/state',{headers:apiHeaders(),cache:'no-store'});
    if(res.status===401){
      document.getElementById('authMask').style.display='flex';
      return;
    }
    state=await res.json();
    document.getElementById('dot').classList.add('ok');
    if(!catalog) loadCatalog();
    renderAll();
  }catch(_){
    document.getElementById('dot').classList.remove('ok');
  }
  setTimeout(poll, 45);
}
poll();
</script>
</body>
</html>
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_encoder_produces_valid_format_and_dimensions() {
        assert_eq!(format_info_ecc_l(0), 0x77C4);
        let q1 = encode_qr("http://192.168.1.42:7480");
        assert_eq!(q1.size, 25);
        assert_eq!(q1.modules.len(), 25 * 25);
        // Top-left finder corners must be dark
        assert!(q1.get(0, 0));
        assert!(q1.get(6, 6));
        assert!(q1.get(3, 3));
        assert!(!q1.get(1, 1));
        // Longer URL upgrades smoothly to Version 3
        let q2 = encode_qr("http://192.168.100.254:7480/fihhlab-remote-session");
        assert_eq!(q2.size, 29);
        assert_eq!(q2.modules.len(), 29 * 29);
    }

    #[test]
    fn remote_state_json_has_balanced_braces_and_brackets() {
        let st = SharedRemoteState::default();
        let json = serialize_state_json(&st.telemetry, 2, false);
        assert!(json.starts_with("{\"theme\":2,"));
        let mut depth_brace = 0i32;
        let mut depth_brack = 0i32;
        let mut in_str = false;
        let mut esc = false;
        for ch in json.chars() {
            if esc {
                esc = false;
                continue;
            }
            if in_str {
                if ch == '\\' {
                    esc = true;
                } else if ch == '"' {
                    in_str = false;
                }
                continue;
            }
            match ch {
                '"' => in_str = true,
                '{' => depth_brace += 1,
                '}' => depth_brace -= 1,
                '[' => depth_brack += 1,
                ']' => depth_brack -= 1,
                _ => {}
            }
            assert!(depth_brace >= 0 && depth_brack >= 0, "Unbalanced JSON: {}", json);
        }
        assert_eq!(depth_brace, 0);
        assert_eq!(depth_brack, 0);
        assert!(!in_str);
    }
}
