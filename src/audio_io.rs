#[cfg(target_os = "linux")]
pub mod platform {
    use crate::engine::FihhlabEngine;
    use jack::{AudioIn, AudioOut, AsyncClient, Client, ClientOptions, Port, PortFlags};

    pub struct AudioPorts {
        pub in_port: Port<AudioIn>,
        pub out_l: Port<AudioOut>,
        pub out_r: Port<AudioOut>,
    }

    pub struct AudioRouter {
        ctrl: Client,
    }

    pub fn init_audio_client() -> Result<(Client, usize, AudioPorts), String> {
        let (client, _status) =
            Client::new("fihhlab", ClientOptions::NO_START_SERVER)
                .map_err(|e| format!("PipeWire/JACK no activo: {}", e))?;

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
            AudioRouter { ctrl: jack_ctrl },
            available_inputs,
            available_outputs,
            selected_input,
            selected_out_l,
            selected_out_r,
        ))
    }

    impl AudioRouter {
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
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    pub struct AudioPorts {}

    pub struct AudioRouter {
        pub selected_input: Arc<Mutex<String>>,
        pub selected_out_l: Arc<Mutex<String>>,
        pub selected_out_r: Arc<Mutex<String>>,
        pub restart_flag: Arc<Mutex<bool>>,
    }

    pub struct RunningEngineHandle {
        _thread_stop: Arc<Mutex<bool>>,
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

    fn list_windows_devices() -> (Vec<String>, Vec<String>) {
        let host = cpal::default_host();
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

    pub fn start_audio_engine(
        _client: (),
        mut engine: FihhlabEngine,
    ) -> Result<(RunningEngineHandle, AudioRouter, Vec<String>, Vec<String>, String, String, String), String> {
        let (available_inputs, available_outputs) = list_windows_devices();

        let sel_in = available_inputs.first().cloned().unwrap_or_default();
        let sel_l = available_outputs.first().cloned().unwrap_or_default();
        let sel_r = available_outputs.get(1).cloned().unwrap_or_else(|| sel_l.clone());

        let shared_in = Arc::new(Mutex::new(sel_in.clone()));
        let shared_l = Arc::new(Mutex::new(sel_l.clone()));
        let shared_r = Arc::new(Mutex::new(sel_r.clone()));
        let restart_flag = Arc::new(Mutex::new(false));
        let stop_flag = Arc::new(Mutex::new(false));

        let t_in = shared_in.clone();
        let t_l = shared_l.clone();
        let t_r = shared_r.clone();
        let t_restart = restart_flag.clone();
        let t_stop = stop_flag.clone();

        thread::spawn(move || {
            let block_size = 256usize;
            let mut in_buf = vec![0.0f32; block_size];
            let mut out_l_buf = vec![0.0f32; block_size];
            let mut out_r_buf = vec![0.0f32; block_size];

            let host = cpal::default_host();
            let mut current_in_name = t_in.lock().unwrap().clone();
            let mut current_out_name = t_l.lock().unwrap().clone();

            let mut out_stream = host.default_output_device().and_then(|dev| {
                let cfg = dev.default_output_config().ok()?;
                let sr = cfg.sample_rate().0 as f32;
                let channels = cfg.channels() as usize;
                let shared_samples = Arc::new(Mutex::new((vec![0.0f32; block_size], vec![0.0f32; block_size])));
                let prod_samples = shared_samples.clone();

                let stream = dev
                    .build_output_stream(
                        &cfg.into(),
                        move |data: &mut [f32], _| {
                            let (l_ref, r_ref) = {
                                let guard = prod_samples.lock().unwrap();
                                (guard.0.clone(), guard.1.clone())
                            };
                            let frames = data.len() / channels.max(1);
                            for f in 0..frames {
                                let idx = f % block_size;
                                let l = l_ref.get(idx).copied().unwrap_or(0.0);
                                let r = r_ref.get(idx).copied().unwrap_or(l);
                                if channels == 1 {
                                    data[f] = (l + r) * 0.5;
                                } else {
                                    data[f * channels] = l;
                                    data[f * channels + 1] = r;
                                }
                            }
                        },
                        |_| {},
                        None,
                    )
                    .ok()?;
                let _ = stream.play();
                Some((stream, shared_samples, sr))
            });

            loop {
                if *t_stop.lock().unwrap() {
                    break;
                }

                let desired_in = t_in.lock().unwrap().clone();
                let desired_out = t_l.lock().unwrap().clone();
                let wants_restart = *t_restart.lock().unwrap();

                if wants_restart || desired_in != current_in_name || desired_out != current_out_name {
                    current_in_name = desired_in;
                    current_out_name = desired_out;
                    *t_restart.lock().unwrap() = false;

                    if let Some(dev) = host
                        .output_devices()
                        .ok()
                        .and_then(|mut it| it.find(|d| d.name().ok().as_deref() == Some(current_out_name.as_str())))
                        .or_else(|| host.default_output_device())
                    {
                        if let Ok(cfg) = dev.default_output_config() {
                            let sr = cfg.sample_rate().0 as f32;
                            let channels = cfg.channels() as usize;
                            let shared_samples =
                                Arc::new(Mutex::new((vec![0.0f32; block_size], vec![0.0f32; block_size])));
                            let prod_samples = shared_samples.clone();
                            if let Ok(stream) = dev.build_output_stream(
                                &cfg.into(),
                                move |data: &mut [f32], _| {
                                    let (l_ref, r_ref) = {
                                        let guard = prod_samples.lock().unwrap();
                                        (guard.0.clone(), guard.1.clone())
                                    };
                                    let frames = data.len() / channels.max(1);
                                    for f in 0..frames {
                                        let idx = f % block_size;
                                        let l = l_ref.get(idx).copied().unwrap_or(0.0);
                                        let r = r_ref.get(idx).copied().unwrap_or(l);
                                        if channels == 1 {
                                            data[f] = (l + r) * 0.5;
                                        } else {
                                            data[f * channels] = l;
                                            data[f * channels + 1] = r;
                                        }
                                    }
                                },
                                |_| {},
                                None,
                            ) {
                                let _ = stream.play();
                                out_stream = Some((stream, shared_samples, sr));
                            }
                        }
                    }
                }

                let sr_actual = out_stream.as_ref().map(|x| x.2).unwrap_or(engine.sample_rate);
                engine.sample_rate = sr_actual;
                engine.process_audio_buffers(
                    &in_buf,
                    &mut out_l_buf,
                    &mut out_r_buf,
                    false,
                    false,
                    false,
                );

                if let Some((_, ref shared_samples, _)) = out_stream {
                    if let Ok(mut guard) = shared_samples.lock() {
                        guard.0.copy_from_slice(&out_l_buf);
                        guard.1.copy_from_slice(&out_r_buf);
                    }
                }

                let _ = t_r.lock().unwrap();
                thread::sleep(Duration::from_millis(4));
            }
        });

        Ok((
            RunningEngineHandle {
                _thread_stop: stop_flag,
            },
            AudioRouter {
                selected_input: shared_in,
                selected_out_l: shared_l,
                selected_out_r: shared_r,
                restart_flag,
            },
            available_inputs,
            available_outputs,
            sel_in,
            sel_l,
            sel_r,
        ))
    }

    impl AudioRouter {
        pub fn refresh_ports(&self) -> (Vec<String>, Vec<String>) {
            list_windows_devices()
        }

        pub fn apply_routing(
            &self,
            _available_inputs: &[String],
            _available_outputs: &[String],
            selected_input: &str,
            selected_out_l: &str,
            selected_out_r: &str,
        ) {
            *self.selected_input.lock().unwrap() = selected_input.to_string();
            *self.selected_out_l.lock().unwrap() = selected_out_l.to_string();
            *self.selected_out_r.lock().unwrap() = selected_out_r.to_string();
            *self.restart_flag.lock().unwrap() = true;
        }
    }
}