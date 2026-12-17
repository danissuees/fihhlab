#[cfg(target_os = "linux")]
pub mod platform {
    use crate::engine::FihhlabEngine;
    use jack::{AudioIn, AudioOut, AsyncClient, Client, ClientOptions, Port, PortFlags};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    pub struct AudioPorts {
        pub in_port: Port<AudioIn>,
        pub out_l: Port<AudioOut>,
        pub out_r: Port<AudioOut>,
    }

    pub struct AudioRouter {
        ctrl: Client,
        live_buf: Arc<AtomicUsize>,
    }

    pub fn init_audio_client() -> Result<(Client, usize, AudioPorts), String> {
        let (client, _status) =
            Client::new("fihhlab", ClientOptions::NO_START_SERVER)
                .map_err(|e| format!("PipeWire/JACK no activo: {}", e))?;

        let _ = client.set_buffer_size(512);
        let sr = client.sample_rate() as usize;
        let in_port = client
            .register_port("in_mono", AudioIn::default())
            .map_err(|e| format!("Error registrando entrada: {}", e))?;
        let out_l = client
            .register_port("out_l", AudioOut::default())
            .map_err(|e| format!("Error registrando salida L: {}", e))?;
        let out_r = client
            .register_port("out_r", AudioOut::default())
            .map_err(|e| format!("Error registrando salida R: {}", e))?;

        Ok((client, sr, AudioPorts { in_port, out_l, out_r }))
    }

    pub fn start_audio_engine(
        client: Client,
        engine: FihhlabEngine,
    ) -> Result<(AsyncClient<(), FihhlabEngine>, AudioRouter, Vec<String>, Vec<String>, String, String, String), String> {
        let live_buf = Arc::new(AtomicUsize::new((client.buffer_size() as usize).max(64)));
        let active_client = client
            .activate_async((), engine)
            .map_err(|e| format!("Error activando JACK: {}", e))?;

        let available_inputs: Vec<String> = active_client
            .as_client()
            .ports(None, None, PortFlags::IS_OUTPUT)
            .into_iter()
            .filter(|p| !p.starts_with("fihhlab:"))
            .collect();

        let available_outputs: Vec<String> = active_client
            .as_client()
            .ports(None, None, PortFlags::IS_INPUT)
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

        let playbacks: Vec<_> = available_outputs
            .iter()
            .filter(|p| p.contains("playback"))
            .collect();
        if playbacks.len() >= 2 {
            selected_out_l = playbacks[0].clone();
            selected_out_r = playbacks[1].clone();
            let _ = active_client.as_client().connect_ports_by_name("fihhlab:out_l", playbacks[0]);
            let _ = active_client.as_client().connect_ports_by_name("fihhlab:out_r", playbacks[1]);
        }

        let (jack_ctrl, _) = Client::new("fihhlab_ctrl", ClientOptions::NO_START_SERVER)
            .map_err(|e| format!("Error control JACK: {}", e))?;

        Ok((
            active_client,
            AudioRouter { ctrl: jack_ctrl, live_buf },
            available_inputs,
            available_outputs,
            selected_input,
            selected_out_l,
            selected_out_r,
        ))
    }

    impl AudioRouter {
        pub fn supports_asio() -> bool {
            false
        }

        pub fn current_backend_is_asio(&self) -> bool {
            false
        }

        pub fn set_backend_asio(&self, _use_asio: bool) {}

        pub fn open_asio_control_panel(&self) {}

        pub fn is_asio_paused(&self) -> bool {
            false
        }

        pub fn resume_asio(&self) {}

        pub fn current_buffer_size(&self) -> usize {
            self.live_buf.load(Ordering::Relaxed).max(16)
        }

        pub fn current_sample_rate(&self) -> f32 {
            self.ctrl.sample_rate() as f32
        }

        pub fn set_buffer_size(&self, size: usize) -> Result<(), String> {
            let sz = size.clamp(64, 4096);
            self.live_buf.store(sz, Ordering::Relaxed);
            // Try JACK API first, and also apply PipeWire-JACK quantum if pw-metadata is available
            let jack_res = self
                .ctrl
                .set_buffer_size(sz as u32)
                .map_err(|e| format!("Error buffer JACK: {}", e));
            let pw_ok = std::process::Command::new("pw-metadata")
                .args(["-n", "settings", "0", "clock.force-quantum", &sz.to_string()])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if pw_ok { Ok(()) } else { jack_res }
        }

        pub fn apply_routing_and_buffer(
            &self,
            available_inputs: &[String],
            available_outputs: &[String],
            selected_input: &str,
            selected_out_l: &str,
            selected_out_r: &str,
            buffer_size: usize,
        ) -> Result<(), String> {
            self.apply_routing(
                available_inputs,
                available_outputs,
                selected_input,
                selected_out_l,
                selected_out_r,
            );
            self.set_buffer_size(buffer_size)
        }

        pub fn refresh_ports(&self) -> (Vec<String>, Vec<String>) {
            let inputs = self
                .ctrl
                .ports(None, None, PortFlags::IS_OUTPUT)
                .into_iter()
                .filter(|p| !p.starts_with("fihhlab:"))
                .collect();

            let outputs = self
                .ctrl
                .ports(None, None, PortFlags::IS_INPUT)
                .into_iter()
                .filter(|p| !p.starts_with("fihhlab:"))
                .collect();

            (inputs, outputs)
        }

        pub fn apply_routing(
            &self,
            available_inputs: &[String],
            available_outputs: &[String],
            selected_input: &str,
            selected_out_l: &str,
            selected_out_r: &str,
        ) {
            for inp in available_inputs {
                let _ = self.ctrl.disconnect_ports_by_name(inp, "fihhlab:in_mono");
            }
            if !selected_input.is_empty() {
                let _ = self.ctrl.connect_ports_by_name(selected_input, "fihhlab:in_mono");
            }

            for outp in available_outputs {
                let _ = self.ctrl.disconnect_ports_by_name("fihhlab:out_l", outp);
                let _ = self.ctrl.disconnect_ports_by_name("fihhlab:out_r", outp);
            }
            if !selected_out_l.is_empty() {
                let _ = self.ctrl.connect_ports_by_name("fihhlab:out_l", selected_out_l);
            }
            if !selected_out_r.is_empty() {
                let _ = self.ctrl.connect_ports_by_name("fihhlab:out_r", selected_out_r);
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub mod platform {
    use crate::engine::FihhlabEngine;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{BufferSize, Sample, SampleFormat, Stream, StreamConfig};
    use rtrb::{Consumer, Producer, RingBuffer};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    const DEFAULT_BUFFER_SIZE: usize = 128;

    const HIGH_PRIORITY_CLASS: u32 = 0x0000_0080;
    const THREAD_PRIORITY_TIME_CRITICAL: i32 = 15;

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn timeBeginPeriod(u_period: u32) -> u32;
        fn timeEndPeriod(u_period: u32) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetPriorityClass(h_process: isize, dw_priority_class: u32) -> i32;
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(h_thread: isize, n_priority: i32) -> i32;
    }

    #[link(name = "avrt")]
    unsafe extern "system" {
        fn AvSetMmThreadCharacteristicsW(task_name: *const u16, task_index: *mut u32) -> isize;
        fn AvRevertMmThreadCharacteristics(avrt_handle: isize) -> i32;
    }

    struct MmcssGuard(isize);
    impl Drop for MmcssGuard {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe {
                    let _ = AvRevertMmThreadCharacteristics(self.0);
                }
            }
        }
    }

    #[inline]
    fn boost_audio_thread_once() {
        std::thread_local! {
            static BOOSTED: std::cell::RefCell<Option<MmcssGuard>> = const { std::cell::RefCell::new(None) };
        }
        BOOSTED.with(|b| {
            let mut slot = b.borrow_mut();
            if slot.is_some() {
                return;
            }
            let handle = unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
                const PRO_AUDIO: [u16; 10] = [
                    b'P' as u16, b'r' as u16, b'o' as u16, b' ' as u16, b'A' as u16,
                    b'u' as u16, b'd' as u16, b'i' as u16, b'o' as u16, 0,
                ];
                let mut task_idx: u32 = 0;
                AvSetMmThreadCharacteristicsW(PRO_AUDIO.as_ptr(), &mut task_idx)
            };
            *slot = Some(MmcssGuard(handle));
        });
    }

    struct WindowsTimerGuard;
    impl Drop for WindowsTimerGuard {
        fn drop(&mut self) {
            unsafe {
                timeEndPeriod(1);
            }
        }
    }

    pub struct AudioPorts {}

    struct StreamHolder {
        engine: Arc<Mutex<FihhlabEngine>>,
        in_stream: Option<Stream>,
        out_stream: Option<Stream>,
        asio_stream: Option<crate::asio_win::NativeAsioStream>,
        selected_input: String,
        selected_out_l: String,
        selected_out_r: String,
        buffer_size: usize,
        sample_rate: f32,
        use_asio: bool,
    }

    pub struct AudioRouter {
        holder: Arc<Mutex<StreamHolder>>,
    }

    pub struct RunningEngineHandle {
        holder: Arc<Mutex<StreamHolder>>,
        _timer_guard: WindowsTimerGuard,
    }

    impl Drop for RunningEngineHandle {
        fn drop(&mut self) {
            if let Ok(mut h) = self.holder.lock() {
                h.in_stream = None;
                h.out_stream = None;
                h.asio_stream = None;
            }
        }
    }

    fn get_host(use_asio: bool) -> cpal::Host {
        #[cfg(feature = "asio")]
        if use_asio {
            if let Ok(h) = cpal::host_from_id(cpal::HostId::Asio) {
                return h;
            }
        }
        let _ = use_asio;
        cpal::default_host()
    }

    pub fn init_audio_client() -> Result<((), usize, AudioPorts), String> {
        let host = cpal::default_host();
        let sr = host
            .default_output_device()
            .and_then(|d| d.default_output_config().ok())
            .map(|c| c.sample_rate().0 as usize)
            .unwrap_or(48000);

        Ok(((), sr, AudioPorts {}))
    }

    fn list_windows_devices(use_asio: bool) -> (Vec<String>, Vec<String>) {
        if use_asio {
            let names: Vec<String> = crate::asio_win::list_asio_drivers()
                .into_iter()
                .map(|d| d.name)
                .collect();
            return (names.clone(), names);
        }
        let host = get_host(false);
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();

        if let Ok(devs) = host.input_devices() {
            for d in devs {
                if let Ok(name) = d.name() {
                    inputs.push(name);
                }
            }
        }
        if let Ok(devs) = host.output_devices() {
            for d in devs {
                if let Ok(name) = d.name() {
                    outputs.push(name);
                }
            }
        }
        (inputs, outputs)
    }

    struct CallbackScratch {
        in_buf: Vec<f32>,
        out_l: Vec<f32>,
        out_r: Vec<f32>,
        in_rx: Option<Consumer<f32>>,
        in_sr: f32,
        out_sr: f32,
        in_primed: bool,
        last_in_sample: f32,
        min_avail_window: usize,
        avail_window_cnt: usize,
        resample_q: VecDeque<f32>,
        resample_pos: f64,
    }

    impl CallbackScratch {
        fn new(in_rx: Option<Consumer<f32>>, in_sr: f32, out_sr: f32) -> Self {
            Self {
                in_buf: vec![0.0; 4096],
                out_l: vec![0.0; 4096],
                out_r: vec![0.0; 4096],
                in_rx,
                in_sr,
                out_sr,
                in_primed: false,
                last_in_sample: 0.0,
                min_avail_window: usize::MAX,
                avail_window_cnt: 0,
                resample_q: VecDeque::with_capacity(16384),
                resample_pos: 0.0,
            }
        }

        fn render(&mut self, engine: &Arc<Mutex<FihhlabEngine>>, frames: usize) {
            if frames > self.in_buf.len() {
                self.in_buf.resize(frames, 0.0);
                self.out_l.resize(frames, 0.0);
                self.out_r.resize(frames, 0.0);
            }

            let in_slice = &mut self.in_buf[..frames];
            in_slice.fill(0.0);

            let mut est_latency = frames;
            if let Some(ref mut in_rx) = self.in_rx {
                // Fixed ~1.3ms jitter cushion independent of output buffer size:
                // lets the user pick a larger output buffer for glitch-free playback
                // without inflating input-to-output monitoring latency.
                let target_cushion: usize = 64;
                est_latency = (frames + target_cushion).min(4096);
                if (self.in_sr - self.out_sr).abs() < 1.0 {
                    let avail = in_rx.slots();
                    if !self.in_primed {
                        if avail >= frames {
                            self.in_primed = true;
                        }
                    }
                    if self.in_primed {
                        // Track leftover samples after reading `frames` to keep latency pinned near ~1.3ms
                        let leftover = avail.saturating_sub(frames);
                        self.min_avail_window = self.min_avail_window.min(leftover);
                        self.avail_window_cnt += 1;
                        if self.avail_window_cnt >= 12 {
                            let excess = self.min_avail_window.saturating_sub(target_cushion + 32);
                            if excess > 0 {
                                let drop_n = excess.min(leftover.saturating_sub(target_cushion));
                                for _ in 0..drop_n {
                                    let _ = in_rx.pop();
                                }
                            }
                            self.min_avail_window = usize::MAX;
                            self.avail_window_cnt = 0;
                        }
                        for dst in in_slice.iter_mut() {
                            match in_rx.pop() {
                                Ok(s) => {
                                    self.last_in_sample = s;
                                    *dst = s;
                                }
                                Err(_) => {
                                    self.last_in_sample *= 0.995;
                                    *dst = self.last_in_sample;
                                }
                            }
                        }
                    }
                } else {
                    let ratio = (self.in_sr as f64) / (self.out_sr as f64);
                    let need_in = (frames as f64 * ratio).ceil() as usize;
                    let prime_q = need_in + target_cushion;
                    let max_q = (need_in * 2 + 256).max(512);
                    while let Ok(s) = in_rx.pop() {
                        if self.resample_q.len() < 16380 {
                            self.resample_q.push_back(s);
                        }
                    }
                    if !self.in_primed && self.resample_q.len() >= prime_q {
                        self.in_primed = true;
                    }
                    if self.in_primed {
                        if self.resample_q.len() > max_q {
                            let drop_n = self.resample_q.len().saturating_sub(max_q / 2);
                            self.resample_q.drain(..drop_n);
                            self.resample_pos = 0.0;
                        }
                        for dst in in_slice.iter_mut() {
                            let idx = self.resample_pos as usize;
                            if idx + 1 < self.resample_q.len() {
                                let frac = (self.resample_pos - idx as f64) as f32;
                                let s0 = self.resample_q[idx];
                                let s1 = self.resample_q[idx + 1];
                                let s = s0 + (s1 - s0) * frac;
                                self.last_in_sample = s;
                                *dst = s;
                                self.resample_pos += ratio;
                            } else {
                                self.last_in_sample *= 0.995;
                                *dst = self.last_in_sample;
                            }
                        }
                        let consumed = self.resample_pos.floor() as usize;
                        if consumed > 0 && consumed <= self.resample_q.len() {
                            self.resample_q.drain(..consumed);
                            self.resample_pos -= consumed as f64;
                        }
                    }
                }
            }

            if let Ok(mut eng) = engine.try_lock() {
                eng.sample_rate = self.out_sr;
                eng.rec_latency_samples = est_latency;
                eng.process_audio_buffers(
                    &self.in_buf[..frames],
                    &mut self.out_l[..frames],
                    &mut self.out_r[..frames],
                    false,
                    false,
                    false,
                );
            } else {
                self.out_l[..frames].fill(0.0);
                self.out_r[..frames].fill(0.0);
            }
        }
    }

    fn build_output_stream_direct(
        dev: &cpal::Device,
        cfg: &cpal::SupportedStreamConfig,
        buf_sz: usize,
        use_asio: bool,
        engine: Arc<Mutex<FihhlabEngine>>,
        in_rx: Option<Consumer<f32>>,
        in_sr: f32,
    ) -> Option<Stream> {
        let channels = cfg.channels() as usize;
        let fmt = cfg.sample_format();
        let out_sr = cfg.sample_rate().0 as f32;
        let scratch = Arc::new(Mutex::new(CallbackScratch::new(in_rx, in_sr, out_sr)));

        let try_build = |buffer_size: BufferSize| -> Option<Stream> {
            let mut stream_cfg: StreamConfig = cfg.clone().into();
            stream_cfg.buffer_size = buffer_size;
            let eng_ref = engine.clone();
            let scr_ref = scratch.clone();

            match fmt {
                SampleFormat::F32 => dev
                    .build_output_stream(
                        &stream_cfg,
                        move |data: &mut [f32], _| {
                            boost_audio_thread_once();
                            let ch = channels.max(1);
                            let frames = data.len() / ch;
                            if let Ok(mut sc) = scr_ref.try_lock() {
                                sc.render(&eng_ref, frames);
                                for f in 0..frames {
                                    let l = sc.out_l[f];
                                    let r = sc.out_r[f];
                                    if ch == 1 {
                                        data[f] = (l + r) * 0.5;
                                    } else {
                                        let base = f * ch;
                                        data[base] = l;
                                        data[base + 1] = r;
                                        for c in 2..ch {
                                            data[base + c] = 0.0;
                                        }
                                    }
                                }
                            } else {
                                data.fill(0.0);
                            }
                        },
                        |_| {},
                        None,
                    )
                    .ok(),
                SampleFormat::I16 => dev
                    .build_output_stream(
                        &stream_cfg,
                        move |data: &mut [i16], _| {
                            write_output_conv(data, channels, &eng_ref, &scr_ref);
                        },
                        |_| {},
                        None,
                    )
                    .ok(),
                SampleFormat::I32 => dev
                    .build_output_stream(
                        &stream_cfg,
                        move |data: &mut [i32], _| {
                            write_output_conv(data, channels, &eng_ref, &scr_ref);
                        },
                        |_| {},
                        None,
                    )
                    .ok(),
                SampleFormat::U16 => dev
                    .build_output_stream(
                        &stream_cfg,
                        move |data: &mut [u16], _| {
                            write_output_conv(data, channels, &eng_ref, &scr_ref);
                        },
                        |_| {},
                        None,
                    )
                    .ok(),
                SampleFormat::F64 => dev
                    .build_output_stream(
                        &stream_cfg,
                        move |data: &mut [f64], _| {
                            write_output_conv(data, channels, &eng_ref, &scr_ref);
                        },
                        |_| {},
                        None,
                    )
                    .ok(),
                _ => None,
            }
        };

        // Request low-latency Fixed buffer first on both ASIO and Windows 10/11 WASAPI (IAudioClient3),
        // with graceful fallback to 256 -> Default if the driver does not support the requested size.
        let _ = use_asio;
        try_build(BufferSize::Fixed(buf_sz as u32))
            .or_else(|| if buf_sz < 256 { try_build(BufferSize::Fixed(256)) } else { None })
            .or_else(|| try_build(BufferSize::Default))
    }

    fn write_output_conv<T: Sample + cpal::FromSample<f32>>(
        data: &mut [T],
        channels: usize,
        engine: &Arc<Mutex<FihhlabEngine>>,
        scr_mutex: &Arc<Mutex<CallbackScratch>>,
    ) {
        boost_audio_thread_once();
        let ch = channels.max(1);
        let frames = data.len() / ch;
        if let Ok(mut sc) = scr_mutex.try_lock() {
            sc.render(engine, frames);
            for f in 0..frames {
                let l = sc.out_l[f];
                let r = sc.out_r[f];
                if ch == 1 {
                    data[f] = T::from_sample((l + r) * 0.5);
                } else {
                    let base = f * ch;
                    data[base] = T::from_sample(l);
                    data[base + 1] = T::from_sample(r);
                    for c in 2..ch {
                        data[base + c] = T::from_sample(0.0);
                    }
                }
            }
        } else {
            for s in data.iter_mut() {
                *s = T::from_sample(0.0);
            }
        }
    }

    fn build_input_stream_with_fallback(
        dev: &cpal::Device,
        target_sr: u32,
        buf_sz: usize,
        use_asio: bool,
        in_tx: Producer<f32>,
    ) -> Option<(Stream, f32)> {
        let in_tx = Arc::new(Mutex::new(in_tx));

        let try_config = |cfg: &cpal::SupportedStreamConfig| -> Option<(Stream, f32)> {
            let in_sr = cfg.sample_rate().0 as f32;
            let channels = cfg.channels() as usize;
            let fmt = cfg.sample_format();

            let try_build = |buffer_size: BufferSize| -> Option<Stream> {
                let mut stream_cfg: StreamConfig = cfg.clone().into();
                stream_cfg.buffer_size = buffer_size;
                let tx_ref = in_tx.clone();

                match fmt {
                    SampleFormat::F32 => dev
                        .build_input_stream(
                            &stream_cfg,
                            move |data: &[f32], _| {
                                push_input_samples(data, channels, &tx_ref);
                            },
                            |_| {},
                            None,
                        )
                        .ok(),
                    SampleFormat::I16 => dev
                        .build_input_stream(
                            &stream_cfg,
                            move |data: &[i16], _| {
                                push_input_samples_conv(data, channels, &tx_ref);
                            },
                            |_| {},
                            None,
                        )
                        .ok(),
                    SampleFormat::I32 => dev
                        .build_input_stream(
                            &stream_cfg,
                            move |data: &[i32], _| {
                                push_input_samples_conv(data, channels, &tx_ref);
                            },
                            |_| {},
                            None,
                        )
                        .ok(),
                    SampleFormat::U16 => dev
                        .build_input_stream(
                            &stream_cfg,
                            move |data: &[u16], _| {
                                push_input_samples_conv(data, channels, &tx_ref);
                            },
                            |_| {},
                            None,
                        )
                        .ok(),
                    _ => None,
                }
            };

            // On WASAPI, decouple input capture from a large output buffer:
            // capture does zero DSP, so requesting 64->128 frames keeps live monitoring ultra-responsive
            // even when the user raises the output buffer to 512/1024 for crackle-free playback.
            let in_buf_sz = if use_asio {
                buf_sz as u32
            } else {
                (buf_sz as u32).min(128).max(64)
            };
            let stream = try_build(BufferSize::Fixed(in_buf_sz))
                .or_else(|| if in_buf_sz < 128 { try_build(BufferSize::Fixed(128)) } else { None })
                .or_else(|| try_build(BufferSize::Fixed(256)))
                .or_else(|| try_build(BufferSize::Default))?;
            Some((stream, in_sr))
        };

        // Match output sample rate first so we avoid resampling latency & CPU overhead.
        if let Ok(def_cfg) = dev.default_input_config() {
            if def_cfg.sample_rate().0 == target_sr {
                if let Some(res) = try_config(&def_cfg) {
                    return Some(res);
                }
            }
        }

        if let Ok(configs) = dev.supported_input_configs() {
            let list: Vec<_> = configs.collect();
            for c in &list {
                if c.min_sample_rate().0 <= target_sr && c.max_sample_rate().0 >= target_sr {
                    let cfg = c.clone().with_sample_rate(cpal::SampleRate(target_sr));
                    if let Some(res) = try_config(&cfg) {
                        return Some(res);
                    }
                }
            }
            if let Ok(def_cfg) = dev.default_input_config() {
                if let Some(res) = try_config(&def_cfg) {
                    return Some(res);
                }
            }
            for c in list {
                let cfg = c.with_max_sample_rate();
                if let Some(res) = try_config(&cfg) {
                    return Some(res);
                }
            }
        } else if let Ok(def_cfg) = dev.default_input_config() {
            if let Some(res) = try_config(&def_cfg) {
                return Some(res);
            }
        }

        None
    }

    #[inline]
    fn mix_stereo_input_no_loss(s0: f32, s1: f32, env0: &mut f32, env1: &mut f32) -> f32 {
        let a0 = s0.abs();
        let a1 = s1.abs();
        *env0 = *env0 * 0.998 + a0 * 0.002;
        *env1 = *env1 * 0.998 + a1 * 0.002;
        // Full 0 dB gain for single-channel guitar/mic on 2-ch USB interfaces (no -6dB drop or noise gate)
        if *env0 > *env1 * 4.0 {
            s0
        } else if *env1 > *env0 * 4.0 {
            s1
        } else {
            (s0 + s1) * 0.70710678
        }
    }

    fn push_input_samples(data: &[f32], channels: usize, tx_mutex: &Arc<Mutex<Producer<f32>>>) {
        boost_audio_thread_once();
        std::thread_local! {
            static CH_ENV: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
        }
        let ch = channels.max(1);
        let frames = data.len() / ch;
        let (mut e0, mut e1) = CH_ENV.with(|c| c.get());
        if let Ok(mut tx) = tx_mutex.try_lock() {
            for f in 0..frames {
                let s = if ch >= 2 {
                    mix_stereo_input_no_loss(data[f * ch], data[f * ch + 1], &mut e0, &mut e1)
                } else {
                    data[f]
                };
                let _ = tx.push(if s.is_finite() { s } else { 0.0 });
            }
        }
        CH_ENV.with(|c| c.set((e0, e1)));
    }

    fn push_input_samples_conv<T: Sample>(
        data: &[T],
        channels: usize,
        tx_mutex: &Arc<Mutex<Producer<f32>>>,
    ) where
        f32: cpal::FromSample<T>,
    {
        boost_audio_thread_once();
        std::thread_local! {
            static CH_ENV_C: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
        }
        let ch = channels.max(1);
        let frames = data.len() / ch;
        let (mut e0, mut e1) = CH_ENV_C.with(|c| c.get());
        if let Ok(mut tx) = tx_mutex.try_lock() {
            for f in 0..frames {
                let s = if ch >= 2 {
                    let s0 = data[f * ch].to_sample::<f32>();
                    let s1 = data[f * ch + 1].to_sample::<f32>();
                    mix_stereo_input_no_loss(s0, s1, &mut e0, &mut e1)
                } else {
                    data[f].to_sample::<f32>()
                };
                let _ = tx.push(if s.is_finite() { s } else { 0.0 });
            }
        }
        CH_ENV_C.with(|c| c.set((e0, e1)));
    }

    fn pick_supported_output_config(dev: &cpal::Device) -> Option<cpal::SupportedStreamConfig> {
        let is_handled = |fmt: SampleFormat| {
            matches!(
                fmt,
                SampleFormat::F32
                    | SampleFormat::I32
                    | SampleFormat::I16
                    | SampleFormat::U16
                    | SampleFormat::F64
            )
        };
        if let Ok(def) = dev.default_output_config() {
            if is_handled(def.sample_format()) {
                return Some(def);
            }
        }
        let mut best: Option<(u8, cpal::SupportedStreamConfig)> = None;
        if let Ok(ranges) = dev.supported_output_configs() {
            for r in ranges {
                let fmt = r.sample_format();
                if !is_handled(fmt) {
                    continue;
                }
                let prio = match fmt {
                    SampleFormat::F32 => 0,
                    SampleFormat::I32 => 1,
                    SampleFormat::I16 => 2,
                    SampleFormat::F64 => 3,
                    SampleFormat::U16 => 4,
                    _ => 9,
                };
                let target_sr = if r.min_sample_rate().0 <= 48000 && r.max_sample_rate().0 >= 48000 {
                    cpal::SampleRate(48000)
                } else if r.min_sample_rate().0 <= 44100 && r.max_sample_rate().0 >= 44100 {
                    cpal::SampleRate(44100)
                } else {
                    r.max_sample_rate()
                };
                let cfg = r.with_sample_rate(target_sr);
                if best.as_ref().map_or(true, |(bp, _)| prio < *bp) {
                    best = Some((prio, cfg));
                }
            }
        }
        best.map(|(_, c)| c)
    }

    fn rebuild_streams_once(holder: &mut StreamHolder, use_asio: bool) -> bool {
        holder.in_stream = None;
        holder.out_stream = None;
        holder.asio_stream = None;

        let buf_sz = holder.buffer_size.clamp(64, 4096);
        if use_asio {
            match crate::asio_win::NativeAsioStream::start(
                &holder.selected_out_l,
                buf_sz,
                holder.engine.clone(),
            ) {
                Ok(stream) => {
                    holder.sample_rate = stream.sample_rate;
                    holder.buffer_size = stream.buffer_size;
                    holder.selected_out_l = stream.driver_name.clone();
                    holder.selected_out_r = stream.driver_name.clone();
                    holder.selected_input = stream.driver_name.clone();
                    holder.asio_stream = Some(stream);
                    return true;
                }
                Err(_) => return false,
            }
        }

        let host = get_host(false);

        let default_out_dev = host.default_output_device();
        let out_dev = if default_out_dev
            .as_ref()
            .and_then(|d| d.name().ok())
            .as_deref()
            == Some(holder.selected_out_l.as_str())
        {
            default_out_dev
        } else {
            host.output_devices()
                .ok()
                .and_then(|mut it| {
                    it.find(|d| d.name().ok().as_deref() == Some(holder.selected_out_l.as_str()))
                })
                .or(default_out_dev)
        };

        let out_cfg = out_dev.as_ref().and_then(pick_supported_output_config);
        let out_sr_u32 = out_cfg.as_ref().map(|c| c.sample_rate().0).unwrap_or(48000);
        holder.sample_rate = out_sr_u32 as f32;

        let out_name = out_dev.as_ref().and_then(|d| d.name().ok());
        // In ASIO (or when input & output share the same device), reuse the exact same cpal::Device
        // handle so cpal's AsioStreams shares full-duplex buffers instead of colliding.
        let reuse_out_for_in = use_asio
            || (out_name.is_some()
                && out_name.as_deref() == Some(holder.selected_input.as_str()));

        let separate_in_dev = if reuse_out_for_in {
            None
        } else {
            let default_in_dev = host.default_input_device();
            if default_in_dev
                .as_ref()
                .and_then(|d| d.name().ok())
                .as_deref()
                == Some(holder.selected_input.as_str())
            {
                default_in_dev
            } else {
                host.input_devices()
                    .ok()
                    .and_then(|mut it| {
                        it.find(|d| d.name().ok().as_deref() == Some(holder.selected_input.as_str()))
                    })
                    .or(default_in_dev)
            }
        };

        let mut in_rx_opt: Option<Consumer<f32>> = None;
        let mut in_sr = out_sr_u32 as f32;
        let mut built_in_stream: Option<Stream> = None;

        if let Ok(mut eng) = holder.engine.lock() {
            eng.set_sample_rate(out_sr_u32 as f32);
        }

        let in_dev_ref = if reuse_out_for_in {
            out_dev.as_ref()
        } else {
            separate_in_dev.as_ref()
        };
        if let Some(dev) = in_dev_ref {
            let (in_tx, in_rx) = RingBuffer::<f32>::new(buf_sz.max(512) * 16);
            if let Some((stream, sr)) =
                build_input_stream_with_fallback(dev, out_sr_u32, buf_sz, use_asio, in_tx)
            {
                built_in_stream = Some(stream);
                in_rx_opt = Some(in_rx);
                in_sr = sr;
            }
        }

        if let (Some(dev), Some(cfg)) = (out_dev, out_cfg) {
            if let Some(out_stream) = build_output_stream_direct(
                &dev,
                &cfg,
                buf_sz,
                use_asio,
                holder.engine.clone(),
                in_rx_opt,
                in_sr,
            ) {
                let _ = out_stream.play();
                if let Some(ref in_s) = built_in_stream {
                    let _ = in_s.play();
                }
                holder.out_stream = Some(out_stream);
                holder.in_stream = built_in_stream;
                return true;
            }
        }
        false
    }

    fn rebuild_streams(holder: &mut StreamHolder) {
        let want_asio = holder.use_asio;
        if rebuild_streams_once(holder, want_asio) {
            return;
        }
        // Automatic fallback to WASAPI if ASIO driver failed or is absent
        if want_asio {
            holder.use_asio = false;
            let _ = rebuild_streams_once(holder, false);
        }
    }

    pub fn start_audio_engine(
        _client: (),
        engine: FihhlabEngine,
    ) -> Result<(RunningEngineHandle, AudioRouter, Vec<String>, Vec<String>, String, String, String), String> {
        unsafe {
            timeBeginPeriod(1);
            let _ = SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
        }
        let timer_guard = WindowsTimerGuard;

        // Always start safely on WASAPI; SavedAudioSettings or Settings UI can switch to ASIO
        let use_asio = false;
        let (available_inputs, available_outputs) = list_windows_devices(use_asio);

        let host = get_host(use_asio);
        let default_in = host
            .default_input_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_else(|| available_inputs.first().cloned().unwrap_or_default());
        let default_out = host
            .default_output_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_else(|| available_outputs.first().cloned().unwrap_or_default());

        let sel_in = default_in;
        let sel_l = default_out.clone();
        let sel_r = default_out;
        let initial_sr = engine.sample_rate;

        let holder = Arc::new(Mutex::new(StreamHolder {
            engine: Arc::new(Mutex::new(engine)),
            in_stream: None,
            out_stream: None,
            asio_stream: None,
            selected_input: sel_in.clone(),
            selected_out_l: sel_l.clone(),
            selected_out_r: sel_r.clone(),
            buffer_size: DEFAULT_BUFFER_SIZE,
            sample_rate: initial_sr,
            use_asio,
        }));

        if let Ok(mut h) = holder.lock() {
            rebuild_streams(&mut h);
        }

        Ok((
            RunningEngineHandle {
                holder: holder.clone(),
                _timer_guard: timer_guard,
            },
            AudioRouter { holder },
            available_inputs,
            available_outputs,
            sel_in,
            sel_l,
            sel_r,
        ))
    }

    impl AudioRouter {
        pub fn supports_asio() -> bool {
            true
        }

        pub fn open_asio_control_panel(&self) {
            if let Ok(h) = self.holder.lock() {
                if let Some(ref s) = h.asio_stream {
                    s.open_control_panel();
                }
            }
        }

        pub fn is_asio_paused(&self) -> bool {
            self.holder
                .lock()
                .ok()
                .and_then(|h| h.asio_stream.as_ref().map(|s| s.is_paused_for_panel()))
                .unwrap_or(false)
        }

        pub fn resume_asio(&self) {
            if let Ok(mut h) = self.holder.lock() {
                if h.use_asio {
                    // Full IASIO release + fresh CoCreateInstance so ASIO4ALL immediately commits new WDM devices!
                    rebuild_streams(&mut h);
                }
            }
        }

        pub fn current_backend_is_asio(&self) -> bool {
            self.holder.lock().map(|h| h.use_asio).unwrap_or(false)
        }

        pub fn set_backend_asio(&self, use_asio: bool) {
            if let Ok(mut h) = self.holder.lock() {
                if h.use_asio != use_asio {
                    h.use_asio = use_asio;
                    rebuild_streams(&mut h);
                }
            }
        }

        pub fn current_buffer_size(&self) -> usize {
            self.holder
                .lock()
                .map(|h| {
                    h.asio_stream
                        .as_ref()
                        .map(|s| s.current_buffer_size())
                        .unwrap_or(h.buffer_size)
                })
                .unwrap_or(DEFAULT_BUFFER_SIZE)
        }

        pub fn current_sample_rate(&self) -> f32 {
            self.holder
                .lock()
                .map(|h| {
                    h.asio_stream
                        .as_ref()
                        .map(|s| s.current_sample_rate())
                        .unwrap_or(h.sample_rate)
                })
                .unwrap_or(48000.0)
        }

        pub fn set_buffer_size(&self, size: usize) -> Result<(), String> {
            if let Ok(mut h) = self.holder.lock() {
                h.buffer_size = size.clamp(64, 4096);
                rebuild_streams(&mut h);
            }
            Ok(())
        }

        pub fn apply_routing_and_buffer(
            &self,
            _available_inputs: &[String],
            _available_outputs: &[String],
            selected_input: &str,
            selected_out_l: &str,
            selected_out_r: &str,
            buffer_size: usize,
        ) -> Result<(), String> {
            if let Ok(mut h) = self.holder.lock() {
                h.selected_input = selected_input.to_string();
                h.selected_out_l = selected_out_l.to_string();
                h.selected_out_r = selected_out_r.to_string();
                h.buffer_size = buffer_size.clamp(64, 4096);
                rebuild_streams(&mut h);
            }
            Ok(())
        }

        pub fn refresh_ports(&self) -> (Vec<String>, Vec<String>) {
            let use_asio = self.current_backend_is_asio();
            list_windows_devices(use_asio)
        }

        pub fn apply_routing(
            &self,
            _available_inputs: &[String],
            _available_outputs: &[String],
            selected_input: &str,
            selected_out_l: &str,
            selected_out_r: &str,
        ) {
            if let Ok(mut h) = self.holder.lock() {
                h.selected_input = selected_input.to_string();
                h.selected_out_l = selected_out_l.to_string();
                h.selected_out_r = selected_out_r.to_string();
                rebuild_streams(&mut h);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SavedAudioSettings {
    pub use_asio: bool,
    pub input: String,
    pub out_l: String,
    pub out_r: String,
    pub buffer_size: usize,
    pub dark_mode: bool,
    pub theme_mode: u8,
    pub metro_volume: f32,
    pub metro_sound: u8,
    pub count_in_bars: u8,
    pub input_gain: f32,
    pub ui_scale: f32,
}

impl Default for SavedAudioSettings {
    fn default() -> Self {
        Self {
            use_asio: false,
            input: String::new(),
            out_l: String::new(),
            out_r: String::new(),
            buffer_size: 256,
            dark_mode: true,
            theme_mode: 0,
            metro_volume: 0.75,
            metro_sound: 0,
            count_in_bars: 1,
            input_gain: 1.0,
            ui_scale: 1.0,
        }
    }
}

impl SavedAudioSettings {
    fn config_path() -> std::path::PathBuf {
        #[cfg(target_os = "windows")]
        {
            if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(appdata)
                    .join("fihhlab")
                    .join("audio_settings.cfg");
            }
            if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(local)
                    .join("fihhlab")
                    .join("audio_settings.cfg");
            }
            if let Some(profile) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(profile)
                    .join("AppData")
                    .join("Roaming")
                    .join("fihhlab")
                    .join("audio_settings.cfg");
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(xdg)
                    .join("fihhlab")
                    .join("audio_settings.cfg");
            }
            if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
                return std::path::PathBuf::from(home)
                    .join(".config")
                    .join("fihhlab")
                    .join("audio_settings.cfg");
            }
        }
        std::path::PathBuf::from("fihhlab_audio_settings.cfg")
    }

    pub fn load() -> Option<Self> {
        let path = Self::config_path();
        let text = std::fs::read_to_string(path).ok()?;
        let mut s = Self::default();
        let mut saw_theme = false;
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim();
                let raw_val = v.trim_end_matches('\r');
                let val = raw_val.trim();
                match key {
                    "use_asio" => s.use_asio = val == "1" || val.eq_ignore_ascii_case("true"),
                    "input" => s.input = raw_val.to_string(),
                    "out_l" => s.out_l = raw_val.to_string(),
                    "out_r" => s.out_r = raw_val.to_string(),
                    "buffer_size" => {
                        if let Ok(bs) = val.parse::<usize>() {
                            s.buffer_size = bs.clamp(64, 4096);
                        }
                    }
                    "dark_mode" => {
                        s.dark_mode = val != "0" && !val.eq_ignore_ascii_case("false");
                        if !saw_theme {
                            s.theme_mode = if s.dark_mode { 0 } else { 1 };
                        }
                    }
                    "theme" => {
                        saw_theme = true;
                        s.theme_mode = match val.to_ascii_lowercase().as_str() {
                            "light" | "1" => 1,
                            "field" | "wine" | "burgundy" | "2" => 2,
                            "wii" | "3" | "4" => 3,
                            _ => 0,
                        };
                        s.dark_mode = s.theme_mode == 0 || s.theme_mode == 2;
                    }
                    "metro_vol" => {
                        if let Ok(v) = val.parse::<f32>() {
                            s.metro_volume = v.clamp(0.0, 1.5);
                        }
                    }
                    "metro_sound" => {
                        if let Ok(v) = val.parse::<u8>() {
                            s.metro_sound = v.min(2);
                        }
                    }
                    "count_in_bars" => {
                        if let Ok(v) = val.parse::<u8>() {
                            s.count_in_bars = v.clamp(1, 2);
                        }
                    }
                    "input_gain" => {
                        if let Ok(v) = val.parse::<f32>() {
                            s.input_gain = v.clamp(0.25, 4.0);
                        }
                    }
                    "ui_scale" => {
                        if let Ok(v) = val.parse::<f32>() {
                            s.ui_scale = v.clamp(0.85, 1.25);
                        }
                    }
                    _ => {}
                }
            }
        }
        Some(s)
    }

    pub fn save(&self) {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let theme_str = match self.theme_mode {
            1 => "light",
            2 => "field",
            3 => "wii",
            _ => "dark",
        };
        let body = format!(
            "use_asio={}\ninput={}\nout_l={}\nout_r={}\nbuffer_size={}\ndark_mode={}\ntheme={}\nmetro_vol={:.3}\nmetro_sound={}\ncount_in_bars={}\ninput_gain={:.3}\nui_scale={:.2}\n",
            if self.use_asio { 1 } else { 0 },
            self.input.replace(['\r', '\n'], ""),
            self.out_l.replace(['\r', '\n'], ""),
            self.out_r.replace(['\r', '\n'], ""),
            self.buffer_size.clamp(64, 4096),
            if self.theme_mode == 0 || self.theme_mode == 2 { 1 } else { 0 },
            theme_str,
            self.metro_volume,
            self.metro_sound,
            self.count_in_bars,
            self.input_gain,
            self.ui_scale,
        );
        let _ = std::fs::write(path, body);
    }
}
