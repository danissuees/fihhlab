use libloading::{Library, Symbol};
use std::ffi::{c_char, c_void, CStr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const MAX_VST_SLOTS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VstFormat {
    Vst2,
    Vst3,
    Clap,
    Ladspa,
}

impl VstFormat {
    pub fn label(self) -> &'static str {
        match self {
            VstFormat::Vst2 => "VST2",
            VstFormat::Vst3 => "VST3",
            VstFormat::Clap => "CLAP",
            VstFormat::Ladspa => "LADSPA",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VstPluginInfo {
    pub name: String,
    pub vendor: String,
    pub path: PathBuf,
    pub format: VstFormat,
}

#[derive(Debug, Clone)]
pub struct VstParamInfo {
    pub id: u32,
    pub name: String,
    pub unit: String,
    pub value: f32,
    pub default_value: f32,
}

#[derive(Clone)]
pub struct VstEditorHandle {
    pub kind: VstFormat,
    pub title: String,
    pub open_flag: Arc<AtomicBool>,
    raw_handle: usize, // *mut IEditController (VST3) or *mut AEffect (VST2)
    _lib: Arc<Library>,
}

impl std::fmt::Debug for VstEditorHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VstEditorHandle")
            .field("title", &self.title)
            .field("open", &self.open_flag.load(Ordering::Relaxed))
            .finish()
    }
}

impl VstEditorHandle {
    pub fn is_open(&self) -> bool {
        self.open_flag.load(Ordering::Relaxed)
    }

    pub fn close(&self) {
        self.open_flag.store(false, Ordering::SeqCst);
        #[cfg(target_os = "windows")]
        poll_native_editors();
    }

    pub fn open(&self) -> Result<(), String> {
        if self.raw_handle == 0 {
            return Err("NO PLUGIN UI AVAILABLE".to_string());
        }
        if self.open_flag.swap(true, Ordering::SeqCst) {
            return Ok(()); // already open
        }
        #[cfg(target_os = "windows")]
        {
            match open_win32_editor_on_main_thread(
                self.kind,
                self.raw_handle,
                &self.title,
                self.open_flag.clone(),
                self._lib.clone(),
            ) {
                Ok(()) => Ok(()),
                Err(e) => {
                    self.open_flag.store(false, Ordering::SeqCst);
                    eprintln!("[fihhlab vst ui] {}: {}", self.title, e);
                    Err(e)
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let flag = self.open_flag.clone();
            let lib = self._lib.clone();
            let title = self.title.clone();
            let raw = self.raw_handle;
            let kind = self.kind;
            std::thread::spawn(move || {
                let _keep_lib = lib;
                let res = run_native_editor_window(kind, raw, &title, &flag);
                if let Err(e) = res {
                    eprintln!("[fihhlab vst ui] {}: {}", title, e);
                }
                flag.store(false, Ordering::SeqCst);
            });
            Ok(())
        }
    }
}

#[derive(Debug, Clone)]
pub struct VstSlotUiInfo {
    pub name: String,
    pub path: String,
    pub format: VstFormat,
    pub enabled: bool,
    pub params: Vec<VstParamInfo>,
    pub editor: Option<VstEditorHandle>,
}

/// Dedicated fihhlab plugins directory (auto-created on first scan).
pub fn plugins_dir() -> PathBuf {
    let base = crate::types::projects_dir();
    let dir = base.join("plugins");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Standard OS VST2 / VST3 search paths + dedicated fihhlab/plugins folder.
pub fn vst_search_dirs() -> Vec<(PathBuf, Option<VstFormat>)> {
    let mut dirs = Vec::new();
    dirs.push((plugins_dir(), None));

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            let h = PathBuf::from(home);
            dirs.push((h.join(".vst3"), Some(VstFormat::Vst3)));
            dirs.push((h.join(".clap"), Some(VstFormat::Clap)));
            dirs.push((h.join(".vst"), Some(VstFormat::Vst2)));
            dirs.push((h.join(".lxvst"), Some(VstFormat::Vst2)));
            dirs.push((h.join(".ladspa"), Some(VstFormat::Ladspa)));
        }
        dirs.push((PathBuf::from("/usr/lib/vst3"), Some(VstFormat::Vst3)));
        dirs.push((PathBuf::from("/usr/local/lib/vst3"), Some(VstFormat::Vst3)));
        dirs.push((PathBuf::from("/usr/lib/clap"), Some(VstFormat::Clap)));
        dirs.push((PathBuf::from("/usr/local/lib/clap"), Some(VstFormat::Clap)));
        dirs.push((PathBuf::from("/usr/lib/vst"), Some(VstFormat::Vst2)));
        dirs.push((PathBuf::from("/usr/local/lib/vst"), Some(VstFormat::Vst2)));
        dirs.push((PathBuf::from("/usr/lib/lxvst"), Some(VstFormat::Vst2)));
        dirs.push((PathBuf::from("/usr/lib/ladspa"), Some(VstFormat::Ladspa)));
        dirs.push((PathBuf::from("/usr/local/lib/ladspa"), Some(VstFormat::Ladspa)));
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(cf) = std::env::var_os("COMMONPROGRAMFILES").filter(|v| !v.is_empty()) {
            let cf_path = PathBuf::from(cf);
            dirs.push((cf_path.join("VST3"), Some(VstFormat::Vst3)));
            dirs.push((cf_path.join("CLAP"), Some(VstFormat::Clap)));
        }
        dirs.push((PathBuf::from(r"C:\Program Files\Common Files\VST3"), Some(VstFormat::Vst3)));
        dirs.push((PathBuf::from(r"C:\Program Files\Common Files\CLAP"), Some(VstFormat::Clap)));
        dirs.push((PathBuf::from(r"C:\Program Files\VSTPlugins"), Some(VstFormat::Vst2)));
        dirs.push((PathBuf::from(r"C:\Program Files\Steinberg\VSTPlugins"), Some(VstFormat::Vst2)));
        dirs.push((PathBuf::from(r"C:\Program Files\Common Files\VST2"), Some(VstFormat::Vst2)));
    }

    dirs
}

fn extract_json_string_field(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let mut rest = text;
    while let Some(pos) = rest.find(&needle) {
        rest = &rest[pos + needle.len()..];
        let trimmed = rest.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let after_ws = after_colon.trim_start();
            if let Some(after_q) = after_ws.strip_prefix('"') {
                if let Some(end_q) = after_q.find('"') {
                    let val = after_q[..end_q].trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
        }
    }
    None
}

fn detect_folder_vendor(path: &Path) -> String {
    if let Some(parent) = path.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str()) {
        let low = parent.to_ascii_lowercase();
        let is_root = matches!(
            low.as_str(),
            "plugins"
                | ".vst3"
                | ".vst"
                | ".lxvst"
                | ".clap"
                | ".ladspa"
                | "vst3"
                | "vst2"
                | "vst"
                | "lxvst"
                | "clap"
                | "ladspa"
                | "vstplugins"
                | "common files"
                | "steinberg"
        );
        if !is_root && !parent.trim().is_empty() {
            return parent.trim().to_string();
        }
    }
    "OTHER".to_string()
}

fn detect_vst3_vendor(path: &Path) -> String {
    let info_path = path.join("Contents").join("Resources").join("moduleinfo.json");
    if let Ok(text) = std::fs::read_to_string(&info_path) {
        if let Some(v) = extract_json_string_field(&text, "Vendor") {
            return v;
        }
    }
    detect_folder_vendor(path)
}

fn is_helper_shared_lib(lower: &str) -> bool {
    lower.starts_with("libcarla_")
        || lower.contains("interposer")
        || lower.starts_with("libjack")
        || lower.starts_with("libstdc++")
        || lower.starts_with("libgcc")
        || lower.starts_with("libqt")
        || lower.starts_with("libgtk")
        || lower.contains("_utils.")
        || lower.contains("native-plugin.")
        || lower.contains("bridge-native")
}

fn scan_dir_recursive(dir: &Path, hint: Option<VstFormat>, depth: usize, out: &mut Vec<VstPluginInfo>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let lower = fname.to_ascii_lowercase();

        if lower.ends_with(".vst3") {
            // Only list VST3 bundles/files that actually contain a native binary for this OS
            if resolve_vst3_binary(&path).is_ok() {
                let name = fname[..fname.len() - 5].to_string();
                let vendor = detect_vst3_vendor(&path);
                out.push(VstPluginInfo {
                    name,
                    vendor,
                    path,
                    format: VstFormat::Vst3,
                });
            }
            continue;
        }

        if lower.ends_with(".clap") {
            if path.is_file() {
                let name = fname[..fname.len() - 5].to_string();
                let vendor = detect_folder_vendor(&path);
                out.push(VstPluginInfo {
                    name,
                    vendor,
                    path,
                    format: VstFormat::Clap,
                });
            }
            continue;
        }

        if path.is_dir() {
            // Avoid descending into .vst3 / .clap bundles
            scan_dir_recursive(&path, hint, depth + 1, out);
            continue;
        }

        if is_helper_shared_lib(&lower) {
            continue;
        }

        #[cfg(target_os = "linux")]
        let is_so = lower.ends_with(".so")
            && hint != Some(VstFormat::Vst3)
            && hint != Some(VstFormat::Clap);
        #[cfg(target_os = "windows")]
        let is_so = lower.ends_with(".dll")
            && hint != Some(VstFormat::Vst3)
            && hint != Some(VstFormat::Clap);
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        let is_so = false;

        if is_so {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(fname)
                .to_string();
            let fmt = if hint == Some(VstFormat::Ladspa) {
                VstFormat::Ladspa
            } else {
                VstFormat::Vst2
            };
            let vendor = detect_folder_vendor(&path);
            out.push(VstPluginInfo {
                name: stem,
                vendor,
                path,
                format: fmt,
            });
        }
    }
}

/// Fast metadata-only scan (never loads plugin binaries during scan).
pub fn scan_vst_plugins() -> Vec<VstPluginInfo> {
    let mut found = Vec::new();
    for (dir, hint) in vst_search_dirs() {
        if dir.exists() {
            scan_dir_recursive(&dir, hint, 0, &mut found);
        }
    }
    // Deduplicate by canonical path (or raw path)
    let mut seen = std::collections::HashSet::new();
    found.retain(|p| {
        let key = std::fs::canonicalize(&p.path).unwrap_or_else(|_| p.path.clone());
        seen.insert(key)
    });
    found.sort_by(|a, b| {
        let va = a.vendor.to_ascii_lowercase();
        let vb = b.vendor.to_ascii_lowercase();
        // Put named vendors first, "other" at the end
        (va == "other", va, a.name.to_ascii_lowercase()).cmp(&(
            vb == "other",
            vb,
            b.name.to_ascii_lowercase(),
        ))
    });
    found
}

/// Trait implemented by both VST2 and VST3 loaded plugin instances.
pub trait VstProcessor: Send {
    fn name(&self) -> &str;
    fn format(&self) -> VstFormat;
    fn path(&self) -> &str;
    fn params(&self) -> Vec<VstParamInfo>;
    fn editor_handle(&self) -> Option<VstEditorHandle>;
    fn set_param(&mut self, param_idx: usize, value: f32);
    fn process_stereo(&mut self, buf_l: &mut [f32], buf_r: &mut [f32]);
}

pub struct LoadedVst {
    pub processor: Box<dyn VstProcessor>,
    pub path: PathBuf,
    pub enabled: bool,
    pub cached_params: Vec<VstParamInfo>,
    pub editor: Option<VstEditorHandle>,
}

impl std::fmt::Debug for LoadedVst {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedVst")
            .field("name", &self.processor.name())
            .field("format", &self.processor.format())
            .field("enabled", &self.enabled)
            .finish()
    }
}

impl LoadedVst {
    pub fn ui_info(&self) -> VstSlotUiInfo {
        VstSlotUiInfo {
            name: self.processor.name().to_string(),
            path: self.processor.path().to_string(),
            format: self.processor.format(),
            enabled: self.enabled,
            params: self.cached_params.clone(),
            editor: self.editor.clone(),
        }
    }
}

impl Drop for LoadedVst {
    fn drop(&mut self) {
        if let Some(ref ed) = self.editor {
            ed.close();
        }
    }
}

/// Loads a VST2 or VST3 plugin on the calling thread (never call on audio thread!).
pub fn load_vst_plugin(
    info: &VstPluginInfo,
    sample_rate: f32,
    max_block: usize,
) -> Result<LoadedVst, String> {
    let processor: Box<dyn VstProcessor> = match info.format {
        VstFormat::Vst2 => {
            match Vst2Plugin::load(&info.path, &info.name, sample_rate, max_block) {
                Ok(p) => Box::new(p),
                Err(vst2_err) => {
                    // On Linux, a .so inside fihhlab/plugins might be a LADSPA plugin
                    #[cfg(target_os = "linux")]
                    if let Ok(lp) = LadspaPlugin::load(&info.path, &info.name, sample_rate, max_block) {
                        Box::new(lp)
                    } else {
                        return Err(vst2_err);
                    }
                    #[cfg(not(target_os = "linux"))]
                    return Err(vst2_err);
                }
            }
        }
        VstFormat::Vst3 => Box::new(Vst3Plugin::load(&info.path, &info.name, sample_rate, max_block)?),
        VstFormat::Clap => Box::new(ClapPlugin::load(&info.path, &info.name, sample_rate, max_block)?),
        VstFormat::Ladspa => {
            #[cfg(target_os = "linux")]
            {
                Box::new(LadspaPlugin::load(&info.path, &info.name, sample_rate, max_block)?)
            }
            #[cfg(not(target_os = "linux"))]
            {
                return Err("LADSPA IS LINUX ONLY".to_string());
            }
        }
    };
    let cached_params = processor.params();
    let editor = processor.editor_handle();
    Ok(LoadedVst {
        processor,
        path: info.path.clone(),
        enabled: true,
        cached_params,
        editor,
    })
}

// ============================================================================
// VST2 C-ABI Host (Steinberg VST 2.4 standard layout)
// ============================================================================

const VST2_MAGIC: i32 = 0x5673_7450; // 'VstP'
const EFF_OPEN: i32 = 0;
const EFF_CLOSE: i32 = 1;
const EFF_GET_PARAM_LABEL: i32 = 6;
const EFF_GET_PARAM_NAME: i32 = 8;
const EFF_SET_SAMPLE_RATE: i32 = 10;
const EFF_SET_BLOCK_SIZE: i32 = 11;
const EFF_MAINS_CHANGED: i32 = 12;
const EFF_EDIT_GET_RECT: i32 = 13;
const EFF_EDIT_OPEN: i32 = 14;
const EFF_EDIT_CLOSE: i32 = 15;
const EFF_EDIT_IDLE: i32 = 19;
const EFF_GET_EFFECT_NAME: i32 = 45;
const EFF_START_PROCESS: i32 = 71;
const EFF_STOP_PROCESS: i32 = 72;

#[repr(C)]
struct Vst2ERect {
    top: i16,
    left: i16,
    bottom: i16,
    right: i16,
}

#[repr(C)]
struct VstTimeInfo {
    sample_pos: f64,
    sample_rate: f64,
    nano_seconds: f64,
    ppq_pos: f64,
    tempo: f64,
    bar_start_pos: f64,
    cycle_start_pos: f64,
    cycle_end_pos: f64,
    time_sig_numerator: i32,
    time_sig_denominator: i32,
    smpte_offset: i32,
    smpte_frame_rate: i32,
    samples_to_next_clock: i32,
    flags: i32,
}

static mut VST2_TIME_INFO: VstTimeInfo = VstTimeInfo {
    sample_pos: 0.0,
    sample_rate: 48000.0,
    nano_seconds: 0.0,
    ppq_pos: 0.0,
    tempo: 120.0,
    bar_start_pos: 0.0,
    cycle_start_pos: 0.0,
    cycle_end_pos: 4.0,
    time_sig_numerator: 4,
    time_sig_denominator: 4,
    smpte_offset: 0,
    smpte_frame_rate: 0,
    samples_to_next_clock: 0,
    flags: (1 << 1) | (1 << 10) | (1 << 13), // kVstTransportPlaying | kVstTempoValid | kVstTimeSigValid
};

const AM_AUTOMATE: i32 = 0;
const AM_VERSION: i32 = 1;
const AM_CURRENT_ID: i32 = 2;
const AM_IDLE: i32 = 3;
const AM_GET_TIME: i32 = 7;
const AM_PROCESS_EVENTS: i32 = 8;
const AM_SIZE_WINDOW: i32 = 15;
const AM_GET_SAMPLE_RATE: i32 = 16;
const AM_GET_BLOCK_SIZE: i32 = 17;
const AM_GET_CURRENT_PROCESS_LEVEL: i32 = 23;
const AM_GET_VENDOR_STRING: i32 = 32;
const AM_GET_PRODUCT_STRING: i32 = 33;
const AM_GET_VENDOR_VERSION: i32 = 34;
const AM_CAN_DO: i32 = 37;
const AM_GET_LANGUAGE: i32 = 38;
const AM_BEGIN_EDIT: i32 = 43;
const AM_END_EDIT: i32 = 44;

#[repr(C)]
struct AEffect {
    magic: i32,
    dispatcher: Option<
        unsafe extern "C" fn(
            effect: *mut AEffect,
            opcode: i32,
            index: i32,
            value: isize,
            ptr: *mut c_void,
            opt: f32,
        ) -> isize,
    >,
    process: Option<unsafe extern "C" fn(*mut AEffect, *const *const f32, *mut *mut f32, i32)>,
    set_parameter: Option<unsafe extern "C" fn(*mut AEffect, i32, f32)>,
    get_parameter: Option<unsafe extern "C" fn(*mut AEffect, i32) -> f32>,
    num_programs: i32,
    num_params: i32,
    num_inputs: i32,
    num_outputs: i32,
    flags: i32,
    reserved1: isize,
    reserved2: isize,
    initial_delay: i32,
    real_qualities: i32,
    off_qualities: i32,
    io_ratio: f32,
    object: *mut c_void,
    user: *mut c_void,
    unique_id: i32,
    version: i32,
    process_replacing: Option<
        unsafe extern "C" fn(
            effect: *mut AEffect,
            inputs: *const *const f32,
            outputs: *mut *mut f32,
            sample_frames: i32,
        ),
    >,
}

type Vst2HostCallback =
    unsafe extern "C" fn(*mut AEffect, i32, i32, isize, *mut c_void, f32) -> isize;
type Vst2MainFn = unsafe extern "C" fn(Vst2HostCallback) -> *mut AEffect;

unsafe extern "C" fn vst2_host_callback(
    _effect: *mut AEffect,
    opcode: i32,
    _index: i32,
    _value: isize,
    ptr: *mut c_void,
    _opt: f32,
) -> isize {
    match opcode {
        AM_VERSION => 2400,
        AM_CURRENT_ID => 0,
        AM_IDLE | AM_AUTOMATE | AM_BEGIN_EDIT | AM_END_EDIT | AM_PROCESS_EVENTS | AM_SIZE_WINDOW => 1,
        AM_GET_TIME => std::ptr::addr_of_mut!(VST2_TIME_INFO) as isize,
        AM_GET_SAMPLE_RATE => 48000,
        AM_GET_BLOCK_SIZE => 512,
        AM_GET_CURRENT_PROCESS_LEVEL => 2, // kVstProcessLevelRealtime
        AM_GET_VENDOR_VERSION => 670,
        AM_GET_LANGUAGE => 1, // kVstLangEnglish
        AM_GET_VENDOR_STRING | AM_GET_PRODUCT_STRING => {
            if !ptr.is_null() {
                let name = b"fihhlab\0";
                unsafe {
                    std::ptr::copy_nonoverlapping(name.as_ptr(), ptr as *mut u8, name.len());
                }
            }
            1
        }
        AM_CAN_DO => 1,
        _ => 0,
    }
}

struct Vst2Plugin {
    lib: Arc<Library>,
    effect: *mut AEffect,
    name: String,
    path: String,
    in_bufs: Vec<Vec<f32>>,
    out_bufs: Vec<Vec<f32>>,
    in_ptrs: Vec<*const f32>,
    out_ptrs: Vec<*mut f32>,
}

// Safety: Vst2Plugin is moved once to the audio thread and accessed exclusively from it.
unsafe impl Send for Vst2Plugin {}

impl Vst2Plugin {
    fn load(path: &Path, fallback_name: &str, sample_rate: f32, max_block: usize) -> Result<Self, String> {
        let lib = unsafe { Library::new(path) }.map_err(|e| format!("VST2 LOAD ERR: {}", e))?;

        let entry: Symbol<Vst2MainFn> = unsafe {
            lib.get::<Vst2MainFn>(b"VSTPluginMain\0")
                .or_else(|_| lib.get::<Vst2MainFn>(b"main\0"))
        }
        .map_err(|_| "NOT A VALID VST2 PLUGIN".to_string())?;

        let effect = unsafe { entry(vst2_host_callback) };
        if effect.is_null() {
            return Err("VST2 RETURNED NULL".to_string());
        }
        let magic = unsafe { (*effect).magic };
        if magic != VST2_MAGIC {
            return Err("INVALID VST2 MAGIC".to_string());
        }

        let block = max_block.clamp(64, 4096);
        let (num_in, num_out, name) = unsafe {
            let ef = &*effect;
            if let Some(disp) = ef.dispatcher {
                disp(effect, EFF_OPEN, 0, 0, std::ptr::null_mut(), 0.0);
                disp(effect, EFF_SET_SAMPLE_RATE, 0, 0, std::ptr::null_mut(), sample_rate);
                disp(effect, EFF_SET_BLOCK_SIZE, 0, block as isize, std::ptr::null_mut(), 0.0);
                disp(effect, EFF_MAINS_CHANGED, 0, 1, std::ptr::null_mut(), 0.0);
                disp(effect, EFF_START_PROCESS, 0, 0, std::ptr::null_mut(), 0.0);
            }
            let mut name_buf = [0u8; 64];
            let mut plugin_name = fallback_name.to_string();
            if let Some(disp) = ef.dispatcher {
                disp(
                    effect,
                    EFF_GET_EFFECT_NAME,
                    0,
                    0,
                    name_buf.as_mut_ptr() as *mut c_void,
                    0.0,
                );
                if let Ok(s) = CStr::from_ptr(name_buf.as_ptr() as *const c_char).to_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        plugin_name = trimmed.to_string();
                    }
                }
            }
            (
                (ef.num_inputs.max(2) as usize).min(16),
                (ef.num_outputs.max(2) as usize).min(16),
                plugin_name,
            )
        };

        let in_bufs = vec![vec![0.0f32; block]; num_in];
        let out_bufs = vec![vec![0.0f32; block]; num_out];
        let in_ptrs = vec![std::ptr::null(); num_in];
        let out_ptrs = vec![std::ptr::null_mut(); num_out];

        Ok(Self {
            lib: Arc::new(lib),
            effect,
            name,
            path: path.to_string_lossy().to_string(),
            in_bufs,
            out_bufs,
            in_ptrs,
            out_ptrs,
        })
    }
}

impl VstProcessor for Vst2Plugin {
    fn name(&self) -> &str {
        &self.name
    }

    fn format(&self) -> VstFormat {
        VstFormat::Vst2
    }

    fn path(&self) -> &str {
        &self.path
    }

    fn editor_handle(&self) -> Option<VstEditorHandle> {
        let has_editor = unsafe { ((*self.effect).flags & 1) != 0 }; // effFlagsHasEditor
        if !has_editor {
            return None;
        }
        Some(VstEditorHandle {
            kind: VstFormat::Vst2,
            title: self.name.clone(),
            open_flag: Arc::new(AtomicBool::new(false)),
            raw_handle: self.effect as usize,
            _lib: self.lib.clone(),
        })
    }

    fn params(&self) -> Vec<VstParamInfo> {
        let mut out = Vec::new();
        unsafe {
            let ef = &*self.effect;
            let count = (ef.num_params.max(0) as usize).min(256);
            for i in 0..count {
                let mut nbuf = [0u8; 64];
                let mut ubuf = [0u8; 64];
                if let Some(disp) = ef.dispatcher {
                    disp(self.effect, EFF_GET_PARAM_NAME, i as i32, 0, nbuf.as_mut_ptr() as *mut c_void, 0.0);
                    disp(self.effect, EFF_GET_PARAM_LABEL, i as i32, 0, ubuf.as_mut_ptr() as *mut c_void, 0.0);
                }
                let pname = CStr::from_ptr(nbuf.as_ptr() as *const c_char)
                    .to_str()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let unit = CStr::from_ptr(ubuf.as_ptr() as *const c_char)
                    .to_str()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let val = ef
                    .get_parameter
                    .map(|f| f(self.effect, i as i32).clamp(0.0, 1.0))
                    .unwrap_or(0.5);
                out.push(VstParamInfo {
                    id: i as u32,
                    name: if pname.is_empty() { format!("PARAM {}", i + 1) } else { pname },
                    unit,
                    value: val,
                    default_value: val,
                });
            }
        }
        out
    }

    fn set_param(&mut self, param_idx: usize, value: f32) {
        unsafe {
            let ef = &*self.effect;
            if let Some(set_p) = ef.set_parameter {
                set_p(self.effect, param_idx as i32, value.clamp(0.0, 1.0));
            }
        }
    }

    fn process_stereo(&mut self, buf_l: &mut [f32], buf_r: &mut [f32]) {
        let n = buf_l.len().min(buf_r.len());
        if n == 0 {
            return;
        }
        if n > self.in_bufs[0].len() {
            for b in &mut self.in_bufs {
                b.resize(n, 0.0);
            }
            for b in &mut self.out_bufs {
                b.resize(n, 0.0);
            }
        }

        self.in_bufs[0][..n].copy_from_slice(&buf_l[..n]);
        if self.in_bufs.len() > 1 {
            self.in_bufs[1][..n].copy_from_slice(&buf_r[..n]);
        }
        for c in 2..self.in_bufs.len() {
            self.in_bufs[c][..n].fill(0.0);
        }
        for c in 0..self.out_bufs.len() {
            self.out_bufs[c][..n].fill(0.0);
        }

        for c in 0..self.in_bufs.len() {
            self.in_ptrs[c] = self.in_bufs[c].as_ptr();
        }
        for c in 0..self.out_bufs.len() {
            self.out_ptrs[c] = self.out_bufs[c].as_mut_ptr();
        }

        unsafe {
            let ef = &*self.effect;
            if let Some(proc_fn) = ef.process_replacing {
                proc_fn(
                    self.effect,
                    self.in_ptrs.as_ptr(),
                    self.out_ptrs.as_mut_ptr(),
                    n as i32,
                );
            } else if let Some(proc_fn) = ef.process {
                proc_fn(
                    self.effect,
                    self.in_ptrs.as_ptr(),
                    self.out_ptrs.as_mut_ptr(),
                    n as i32,
                );
            } else {
                return;
            }
        }

        for i in 0..n {
            let l = self.out_bufs[0][i];
            let r = if self.out_bufs.len() > 1 {
                self.out_bufs[1][i]
            } else {
                l
            };
            buf_l[i] = if l.is_finite() { l.clamp(-2.0, 2.0) } else { 0.0 };
            buf_r[i] = if r.is_finite() { r.clamp(-2.0, 2.0) } else { 0.0 };
        }
    }
}

impl Drop for Vst2Plugin {
    fn drop(&mut self) {
        unsafe {
            if !self.effect.is_null() {
                if let Some(disp) = (*self.effect).dispatcher {
                    disp(self.effect, EFF_STOP_PROCESS, 0, 0, std::ptr::null_mut(), 0.0);
                    disp(self.effect, EFF_MAINS_CHANGED, 0, 0, std::ptr::null_mut(), 0.0);
                    disp(self.effect, EFF_CLOSE, 0, 0, std::ptr::null_mut(), 0.0);
                }
            }
        }
    }
}

// ============================================================================
// VST3 C-ABI Host (Steinberg VST3 COM vtables: IPluginFactory / IComponent / IAudioProcessor / IEditController)
// ============================================================================

type TResult = i32;
const K_RESULT_OK: TResult = 0;
#[cfg(target_os = "windows")]
const K_NO_INTERFACE: TResult = 0x8000_4002_u32 as i32;
#[cfg(not(target_os = "windows"))]
const K_NO_INTERFACE: TResult = -1;
#[cfg(target_os = "windows")]
const K_NOT_IMPLEMENTED: TResult = 0x8000_4001_u32 as i32;
#[cfg(not(target_os = "windows"))]
const K_NOT_IMPLEMENTED: TResult = -1;

// Steinberg COM IIDs (Linux/non-COM vs Windows COM byte order handled via helper!)
#[cfg(target_os = "windows")]
const fn iid(a: u32, b: u32, c: u32, d: u32) -> [u8; 16] {
    [
        (a & 0xFF) as u8,
        ((a >> 8) & 0xFF) as u8,
        ((a >> 16) & 0xFF) as u8,
        ((a >> 24) & 0xFF) as u8,
        ((b >> 16) & 0xFF) as u8,
        ((b >> 24) & 0xFF) as u8,
        (b & 0xFF) as u8,
        ((b >> 8) & 0xFF) as u8,
        ((c >> 24) & 0xFF) as u8,
        ((c >> 16) & 0xFF) as u8,
        ((c >> 8) & 0xFF) as u8,
        (c & 0xFF) as u8,
        ((d >> 24) & 0xFF) as u8,
        ((d >> 16) & 0xFF) as u8,
        ((d >> 8) & 0xFF) as u8,
        (d & 0xFF) as u8,
    ]
}

#[cfg(not(target_os = "windows"))]
const fn iid(a: u32, b: u32, c: u32, d: u32) -> [u8; 16] {
    [
        ((a >> 24) & 0xFF) as u8,
        ((a >> 16) & 0xFF) as u8,
        ((a >> 8) & 0xFF) as u8,
        (a & 0xFF) as u8,
        ((b >> 24) & 0xFF) as u8,
        ((b >> 16) & 0xFF) as u8,
        ((b >> 8) & 0xFF) as u8,
        (b & 0xFF) as u8,
        ((c >> 24) & 0xFF) as u8,
        ((c >> 16) & 0xFF) as u8,
        ((c >> 8) & 0xFF) as u8,
        (c & 0xFF) as u8,
        ((d >> 24) & 0xFF) as u8,
        ((d >> 16) & 0xFF) as u8,
        ((d >> 8) & 0xFF) as u8,
        (d & 0xFF) as u8,
    ]
}

const IID_ICOMPONENT: [u8; 16] = iid(0xE831FF31, 0xF2D54301, 0x928EBBEE, 0x25697802);
const IID_IAUDIO_PROCESSOR: [u8; 16] = iid(0x42043F99, 0xB7DA453C, 0xA569E79D, 0x9AAEC33D);
const IID_IEDIT_CONTROLLER: [u8; 16] = iid(0xDCD7BBE3, 0x7742448D, 0xA874AACC, 0x979C759E);
const IID_IHOST_APPLICATION: [u8; 16] = iid(0x58E595CC, 0xDB2D4969, 0x8B6AAF8C, 0x36A664E5);
const IID_ICOMPONENT_HANDLER: [u8; 16] = iid(0x93A0BEA3, 0x0BD045DB, 0x8E890B0C, 0xC1E46AC6);
const IID_ICONNECTION_POINT: [u8; 16] = iid(0x70A4156F, 0x6E6E4026, 0x989148BF, 0xAA60D8D1);
const IID_IEVENT_LIST: [u8; 16] = iid(0x3A2C4214, 0x346349FE, 0xB2C4F397, 0xB9695A44);
const IID_IPARAMETER_CHANGES: [u8; 16] = iid(0xA4779663, 0x0BB64A56, 0xB44384A8, 0x466FEB9D);
const IID_IPARAM_VALUE_QUEUE: [u8; 16] = iid(0x01263A18, 0xED074F6F, 0x98C9D356, 0x4686F9BA);
const IID_IPLUG_FRAME: [u8; 16] = iid(0x367FAF01, 0xAFA94693, 0x8D4DA2A0, 0xED0882A3);
const IID_IRUN_LOOP: [u8; 16] = iid(0x18C35366, 0x97764F1A, 0x9C578383, 0x9A660417);
const IID_IBSTREAM: [u8; 16] = iid(0xC3BF6EA2, 0x30994EF5, 0x9B6BF990, 0x1EE33E9B);
const IID_FUNKNOWN: [u8; 16] = iid(0x00000000, 0x00000000, 0xC0000000, 0x00000046);

#[repr(C)]
struct FUnknownVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const [u8; 16], *mut *mut c_void) -> TResult,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct PFactoryInfo {
    vendor: [u8; 64],
    url: [u8; 256],
    email: [u8; 128],
    flags: i32,
}

#[repr(C)]
struct PClassInfo {
    cid: [u8; 16],
    cardinality: i32,
    category: [u8; 32],
    name: [u8; 64],
}

#[repr(C)]
struct IPluginFactoryVtbl {
    base: FUnknownVtbl,
    get_factory_info: unsafe extern "system" fn(*mut c_void, *mut PFactoryInfo) -> TResult,
    count_classes: unsafe extern "system" fn(*mut c_void) -> i32,
    get_class_info: unsafe extern "system" fn(*mut c_void, i32, *mut PClassInfo) -> TResult,
    create_instance: unsafe extern "system" fn(
        *mut c_void,
        *const [u8; 16],
        *const [u8; 16],
        *mut *mut c_void,
    ) -> TResult,
}

#[repr(C)]
struct IComponentVtbl {
    base: FUnknownVtbl,
    initialize: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    terminate: unsafe extern "system" fn(*mut c_void) -> TResult,
    get_controller_class_id: unsafe extern "system" fn(*mut c_void, *mut [u8; 16]) -> TResult,
    set_io_mode: unsafe extern "system" fn(*mut c_void, i32) -> TResult,
    get_bus_count: unsafe extern "system" fn(*mut c_void, i32, i32) -> i32,
    get_bus_info: unsafe extern "system" fn(*mut c_void, i32, i32, i32, *mut c_void) -> TResult,
    get_routing_info: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> TResult,
    activate_bus: unsafe extern "system" fn(*mut c_void, i32, i32, i32, u8) -> TResult,
    set_active: unsafe extern "system" fn(*mut c_void, u8) -> TResult,
    set_state: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    get_state: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
}

#[repr(C)]
struct ProcessSetup {
    process_mode: i32,
    symbolic_sample_size: i32,
    max_samples_per_block: i32,
    sample_rate: f64,
}

#[repr(C)]
struct AudioBusBuffers {
    num_channels: i32,
    silence_flags: u64,
    channel_buffers_32: *mut *mut f32,
}

#[repr(C)]
struct ProcessData {
    process_mode: i32,
    symbolic_sample_size: i32,
    num_samples: i32,
    num_inputs: i32,
    num_outputs: i32,
    inputs: *mut AudioBusBuffers,
    outputs: *mut AudioBusBuffers,
    input_parameter_changes: *mut c_void,
    output_parameter_changes: *mut c_void,
    input_events: *mut c_void,
    output_events: *mut c_void,
    process_context: *mut c_void,
}

#[repr(C)]
struct IAudioProcessorVtbl {
    base: FUnknownVtbl,
    set_bus_arrangements: unsafe extern "system" fn(*mut c_void, *mut u64, i32, *mut u64, i32) -> TResult,
    get_bus_arrangement: unsafe extern "system" fn(*mut c_void, i32, i32, *mut u64) -> TResult,
    can_process_sample_size: unsafe extern "system" fn(*mut c_void, i32) -> TResult,
    get_latency_samples: unsafe extern "system" fn(*mut c_void) -> u32,
    setup_processing: unsafe extern "system" fn(*mut c_void, *mut ProcessSetup) -> TResult,
    set_processing: unsafe extern "system" fn(*mut c_void, u8) -> TResult,
    process: unsafe extern "system" fn(*mut c_void, *mut ProcessData) -> TResult,
    get_tail_samples: unsafe extern "system" fn(*mut c_void) -> u32,
}

#[repr(C)]
struct Vst3ParameterInfo {
    id: u32,
    title: [u16; 128],
    short_title: [u16; 128],
    units: [u16; 128],
    step_count: i32,
    default_normalized_value: f64,
    unit_id: i32,
    flags: i32,
}

#[repr(C)]
struct IEditControllerVtbl {
    base: FUnknownVtbl,
    initialize: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    terminate: unsafe extern "system" fn(*mut c_void) -> TResult,
    set_component_state: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    set_state: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    get_state: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    get_parameter_count: unsafe extern "system" fn(*mut c_void) -> i32,
    get_parameter_info: unsafe extern "system" fn(*mut c_void, i32, *mut Vst3ParameterInfo) -> TResult,
    get_param_string_by_value: unsafe extern "system" fn(*mut c_void, u32, f64, *mut u16) -> TResult,
    get_param_value_by_string: unsafe extern "system" fn(*mut c_void, u32, *const u16, *mut f64) -> TResult,
    normalized_param_to_plain: unsafe extern "system" fn(*mut c_void, u32, f64) -> f64,
    plain_param_to_normalized: unsafe extern "system" fn(*mut c_void, u32, f64) -> f64,
    get_param_normalized: unsafe extern "system" fn(*mut c_void, u32) -> f64,
    set_param_normalized: unsafe extern "system" fn(*mut c_void, u32, f64) -> TResult,
    set_component_handler: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    create_view: unsafe extern "system" fn(*mut c_void, *const c_char) -> *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ViewRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct IPlugViewVtbl {
    base: FUnknownVtbl,
    is_platform_type_supported: unsafe extern "system" fn(*mut c_void, *const c_char) -> TResult,
    attached: unsafe extern "system" fn(*mut c_void, *mut c_void, *const c_char) -> TResult,
    removed: unsafe extern "system" fn(*mut c_void) -> TResult,
    on_wheel: unsafe extern "system" fn(*mut c_void, f32) -> TResult,
    on_key_down: unsafe extern "system" fn(*mut c_void, u16, i16, i16) -> TResult,
    on_key_up: unsafe extern "system" fn(*mut c_void, u16, i16, i16) -> TResult,
    get_size: unsafe extern "system" fn(*mut c_void, *mut ViewRect) -> TResult,
    on_size: unsafe extern "system" fn(*mut c_void, *mut ViewRect) -> TResult,
    on_focus: unsafe extern "system" fn(*mut c_void, u8) -> TResult,
    set_frame: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    can_resize: unsafe extern "system" fn(*mut c_void) -> TResult,
    check_size_constraint: unsafe extern "system" fn(*mut c_void, *mut ViewRect) -> TResult,
}

#[repr(C)]
struct IPlugFrameVtbl {
    base: FUnknownVtbl,
    resize_view: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut ViewRect) -> TResult,
}

#[repr(C)]
struct IRunLoopVtbl {
    base: FUnknownVtbl,
    register_event_handler: unsafe extern "system" fn(*mut c_void, *mut c_void, i32) -> TResult,
    unregister_event_handler: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    register_timer: unsafe extern "system" fn(*mut c_void, *mut c_void, u64) -> TResult,
    unregister_timer: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
}

#[repr(C)]
struct IEventHandlerVtbl {
    base: FUnknownVtbl,
    on_fd_is_set: unsafe extern "system" fn(*mut c_void, i32),
}

#[repr(C)]
struct ITimerHandlerVtbl {
    base: FUnknownVtbl,
    on_timer: unsafe extern "system" fn(*mut c_void),
}

// Minimal static IHostApplication COM object passed to initialize()
#[repr(C)]
struct IHostApplicationVtbl {
    base: FUnknownVtbl,
    get_name: unsafe extern "system" fn(*mut c_void, *mut u16) -> TResult,
    create_instance: unsafe extern "system" fn(
        *mut c_void,
        *const [u8; 16],
        *const [u8; 16],
        *mut *mut c_void,
    ) -> TResult,
}

#[repr(C)]
struct StaticHostApp {
    vtbl: *const IHostApplicationVtbl,
}

unsafe extern "system" fn host_app_qi(
    this: *mut c_void,
    iid_req: *const [u8; 16],
    obj: *mut *mut c_void,
) -> TResult {
    if iid_req.is_null() || obj.is_null() {
        return K_NO_INTERFACE;
    }
    let req = unsafe { *iid_req };
    if req == IID_FUNKNOWN || req == IID_IHOST_APPLICATION {
        unsafe { *obj = this };
        K_RESULT_OK
    } else {
        unsafe { *obj = std::ptr::null_mut() };
        K_NO_INTERFACE
    }
}
unsafe extern "system" fn host_app_add_ref(_: *mut c_void) -> u32 { 1 }
unsafe extern "system" fn host_app_release(_: *mut c_void) -> u32 { 1 }
unsafe extern "system" fn host_app_get_name(_: *mut c_void, out: *mut u16) -> TResult {
    if !out.is_null() {
        let s: [u16; 8] = [b'f' as u16, b'i' as u16, b'h' as u16, b'h' as u16, b'l' as u16, b'a' as u16, b'b' as u16, 0];
        unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), out, s.len()) };
    }
    K_RESULT_OK
}
unsafe extern "system" fn host_app_create_instance(
    _: *mut c_void,
    _: *const [u8; 16],
    _: *const [u8; 16],
    obj: *mut *mut c_void,
) -> TResult {
    if !obj.is_null() {
        unsafe { *obj = std::ptr::null_mut() };
    }
    K_NOT_IMPLEMENTED
}

static HOST_APP_VTBL: IHostApplicationVtbl = IHostApplicationVtbl {
    base: FUnknownVtbl {
        query_interface: host_app_qi,
        add_ref: host_app_add_ref,
        release: host_app_release,
    },
    get_name: host_app_get_name,
    create_instance: host_app_create_instance,
};

// Minimal single-block IParameterChanges / IParamValueQueue COM implementation for real-time param updates
#[repr(C)]
struct IParamValueQueueVtbl {
    base: FUnknownVtbl,
    get_parameter_id: unsafe extern "system" fn(*mut c_void) -> u32,
    get_point_count: unsafe extern "system" fn(*mut c_void) -> i32,
    get_point: unsafe extern "system" fn(*mut c_void, i32, *mut i32, *mut f64) -> TResult,
    add_point: unsafe extern "system" fn(*mut c_void, i32, f64, *mut i32) -> TResult,
}

#[repr(C)]
struct SingleParamQueue {
    vtbl: *const IParamValueQueueVtbl,
    param_id: u32,
    value: f64,
}

unsafe extern "system" fn pq_qi(_: *mut c_void, _: *const [u8; 16], obj: *mut *mut c_void) -> TResult {
    if !obj.is_null() { unsafe { *obj = std::ptr::null_mut() }; }
    K_NO_INTERFACE
}
unsafe extern "system" fn pq_ref(_: *mut c_void) -> u32 { 1 }
unsafe extern "system" fn pq_get_id(this: *mut c_void) -> u32 {
    unsafe { (*(this as *const SingleParamQueue)).param_id }
}
unsafe extern "system" fn pq_get_count(_: *mut c_void) -> i32 { 1 }
unsafe extern "system" fn pq_get_point(
    this: *mut c_void,
    idx: i32,
    sample_offset: *mut i32,
    value: *mut f64,
) -> TResult {
    if idx != 0 { return -1; }
    unsafe {
        if !sample_offset.is_null() { *sample_offset = 0; }
        if !value.is_null() { *value = (*(this as *const SingleParamQueue)).value; }
    }
    K_RESULT_OK
}
unsafe extern "system" fn pq_add_point(_: *mut c_void, _: i32, _: f64, _: *mut i32) -> TResult { -1 }

static PARAM_QUEUE_VTBL: IParamValueQueueVtbl = IParamValueQueueVtbl {
    base: FUnknownVtbl { query_interface: pq_qi, add_ref: pq_ref, release: pq_ref },
    get_parameter_id: pq_get_id,
    get_point_count: pq_get_count,
    get_point: pq_get_point,
    add_point: pq_add_point,
};

#[repr(C)]
struct IParameterChangesVtbl {
    base: FUnknownVtbl,
    get_parameter_count: unsafe extern "system" fn(*mut c_void) -> i32,
    get_parameter_data: unsafe extern "system" fn(*mut c_void, i32) -> *mut c_void,
    add_parameter_data: unsafe extern "system" fn(*mut c_void, *const u32, *mut i32) -> *mut c_void,
}

#[repr(C)]
struct ParamChangesBox {
    vtbl: *const IParameterChangesVtbl,
    queues: Vec<SingleParamQueue>,
}

unsafe extern "system" fn pc_count(this: *mut c_void) -> i32 {
    unsafe { (*(this as *const ParamChangesBox)).queues.len() as i32 }
}
unsafe extern "system" fn pc_get_data(this: *mut c_void, idx: i32) -> *mut c_void {
    let b = unsafe { &mut *(this as *mut ParamChangesBox) };
    if idx >= 0 && (idx as usize) < b.queues.len() {
        &mut b.queues[idx as usize] as *mut SingleParamQueue as *mut c_void
    } else {
        std::ptr::null_mut()
    }
}
unsafe extern "system" fn pc_add_data(_: *mut c_void, _: *const u32, _: *mut i32) -> *mut c_void {
    std::ptr::null_mut()
}

static PARAM_CHANGES_VTBL: IParameterChangesVtbl = IParameterChangesVtbl {
    base: FUnknownVtbl { query_interface: pc_qi, add_ref: pq_ref, release: pq_ref },
    get_parameter_count: pc_count,
    get_parameter_data: pc_get_data,
    add_parameter_data: pc_add_data,
};

unsafe extern "system" fn pc_qi(
    this: *mut c_void,
    iid_req: *const [u8; 16],
    obj: *mut *mut c_void,
) -> TResult {
    if iid_req.is_null() || obj.is_null() {
        return K_NO_INTERFACE;
    }
    let req = unsafe { *iid_req };
    if req == IID_FUNKNOWN || req == IID_IPARAMETER_CHANGES {
        unsafe { *obj = this };
        K_RESULT_OK
    } else {
        unsafe { *obj = std::ptr::null_mut() };
        K_NO_INTERFACE
    }
}

// IComponentHandler: receives parameter edits from native VST3 plugin GUIs and forwards to audio thread
#[repr(C)]
struct IComponentHandlerVtbl {
    base: FUnknownVtbl,
    begin_edit: unsafe extern "system" fn(*mut c_void, u32) -> TResult,
    perform_edit: unsafe extern "system" fn(*mut c_void, u32, f64) -> TResult,
    end_edit: unsafe extern "system" fn(*mut c_void, u32) -> TResult,
    restart_component: unsafe extern "system" fn(*mut c_void, i32) -> TResult,
}

#[repr(C)]
struct HostComponentHandler {
    vtbl: *const IComponentHandlerVtbl,
    edits: Arc<Mutex<Vec<(u32, f64)>>>,
}

unsafe extern "system" fn ch_qi(
    this: *mut c_void,
    iid_req: *const [u8; 16],
    obj: *mut *mut c_void,
) -> TResult {
    if iid_req.is_null() || obj.is_null() {
        return K_NO_INTERFACE;
    }
    let req = unsafe { *iid_req };
    if req == IID_FUNKNOWN || req == IID_ICOMPONENT_HANDLER {
        unsafe { *obj = this };
        K_RESULT_OK
    } else {
        unsafe { *obj = std::ptr::null_mut() };
        K_NO_INTERFACE
    }
}
unsafe extern "system" fn ch_begin_edit(_: *mut c_void, _: u32) -> TResult { K_RESULT_OK }
unsafe extern "system" fn ch_perform_edit(this: *mut c_void, id: u32, val: f64) -> TResult {
    let h = unsafe { &*(this as *const HostComponentHandler) };
    if let Ok(mut q) = h.edits.lock() {
        if let Some(item) = q.iter_mut().find(|(pid, _)| *pid == id) {
            item.1 = val;
        } else if q.len() < 64 {
            q.push((id, val));
        }
    }
    K_RESULT_OK
}
unsafe extern "system" fn ch_end_edit(_: *mut c_void, _: u32) -> TResult { K_RESULT_OK }
unsafe extern "system" fn ch_restart(_: *mut c_void, _: i32) -> TResult { K_RESULT_OK }

static COMPONENT_HANDLER_VTBL: IComponentHandlerVtbl = IComponentHandlerVtbl {
    base: FUnknownVtbl { query_interface: ch_qi, add_ref: pq_ref, release: pq_ref },
    begin_edit: ch_begin_edit,
    perform_edit: ch_perform_edit,
    end_edit: ch_end_edit,
    restart_component: ch_restart,
};

// IConnectionPoint: links separate IComponent <-> IEditController for preset/meter/IR messages
#[repr(C)]
struct IConnectionPointVtbl {
    base: FUnknownVtbl,
    connect: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    disconnect: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
    notify: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
}

// Empty IEventList so VST3 plugins never dereference null inputEvents/outputEvents
#[repr(C)]
struct IEventListVtbl {
    base: FUnknownVtbl,
    get_event_count: unsafe extern "system" fn(*mut c_void) -> i32,
    get_event: unsafe extern "system" fn(*mut c_void, i32, *mut c_void) -> TResult,
    add_event: unsafe extern "system" fn(*mut c_void, *mut c_void) -> TResult,
}

#[repr(C)]
struct StaticEmptyEventList {
    vtbl: *const IEventListVtbl,
}

unsafe extern "system" fn ev_qi(
    this: *mut c_void,
    iid_req: *const [u8; 16],
    obj: *mut *mut c_void,
) -> TResult {
    if iid_req.is_null() || obj.is_null() {
        return K_NO_INTERFACE;
    }
    let req = unsafe { *iid_req };
    if req == IID_FUNKNOWN || req == IID_IEVENT_LIST {
        unsafe { *obj = this };
        K_RESULT_OK
    } else {
        unsafe { *obj = std::ptr::null_mut() };
        K_NO_INTERFACE
    }
}
unsafe extern "system" fn ev_count(_: *mut c_void) -> i32 { 0 }
unsafe extern "system" fn ev_get(_: *mut c_void, _: i32, _: *mut c_void) -> TResult { -1 }
unsafe extern "system" fn ev_add(_: *mut c_void, _: *mut c_void) -> TResult { K_RESULT_OK }

static EMPTY_EVENT_LIST_VTBL: IEventListVtbl = IEventListVtbl {
    base: FUnknownVtbl { query_interface: ev_qi, add_ref: pq_ref, release: pq_ref },
    get_event_count: ev_count,
    get_event: ev_get,
    add_event: ev_add,
};

// Minimal IBStream COM object for syncing IComponent::getState -> IEditController::setComponentState
#[repr(C)]
struct IBStreamVtbl {
    base: FUnknownVtbl,
    read: unsafe extern "system" fn(*mut c_void, *mut c_void, i32, *mut i32) -> TResult,
    write: unsafe extern "system" fn(*mut c_void, *const c_void, i32, *mut i32) -> TResult,
    seek: unsafe extern "system" fn(*mut c_void, i64, i32, *mut i64) -> TResult,
    tell: unsafe extern "system" fn(*mut c_void, *mut i64) -> TResult,
}

#[repr(C)]
struct MemoryBStream {
    vtbl: *const IBStreamVtbl,
    data: Vec<u8>,
    pos: usize,
}

unsafe extern "system" fn bs_qi(this: *mut c_void, iid_req: *const [u8; 16], obj: *mut *mut c_void) -> TResult {
    if iid_req.is_null() || obj.is_null() {
        return K_NO_INTERFACE;
    }
    let req = unsafe { *iid_req };
    if req == IID_FUNKNOWN || req == IID_IBSTREAM {
        unsafe { *obj = this };
        K_RESULT_OK
    } else {
        unsafe { *obj = std::ptr::null_mut() };
        K_NO_INTERFACE
    }
}
unsafe extern "system" fn bs_read(this: *mut c_void, buf: *mut c_void, num_bytes: i32, num_read: *mut i32) -> TResult {
    let s = unsafe { &mut *(this as *mut MemoryBStream) };
    let want = num_bytes.max(0) as usize;
    let avail = s.data.len().saturating_sub(s.pos);
    let n = want.min(avail);
    if n > 0 && !buf.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(s.data.as_ptr().add(s.pos), buf as *mut u8, n) };
        s.pos += n;
    }
    if !num_read.is_null() {
        unsafe { *num_read = n as i32 };
    }
    K_RESULT_OK
}
unsafe extern "system" fn bs_write(this: *mut c_void, buf: *const c_void, num_bytes: i32, num_written: *mut i32) -> TResult {
    let s = unsafe { &mut *(this as *mut MemoryBStream) };
    let n = num_bytes.max(0) as usize;
    if n > 0 && !buf.is_null() && s.pos + n <= 4 * 1024 * 1024 {
        let slice = unsafe { std::slice::from_raw_parts(buf as *const u8, n) };
        if s.pos + n > s.data.len() {
            s.data.resize(s.pos + n, 0);
        }
        s.data[s.pos..s.pos + n].copy_from_slice(slice);
        s.pos += n;
    }
    if !num_written.is_null() {
        unsafe { *num_written = n as i32 };
    }
    K_RESULT_OK
}
unsafe extern "system" fn bs_seek(this: *mut c_void, pos: i64, mode: i32, result: *mut i64) -> TResult {
    let s = unsafe { &mut *(this as *mut MemoryBStream) };
    let new_pos: i64 = match mode {
        0 => pos,                       // kIBSeekSet
        1 => s.pos as i64 + pos,        // kIBSeekCur
        2 => s.data.len() as i64 + pos, // kIBSeekEnd
        _ => s.pos as i64,
    };
    s.pos = new_pos.clamp(0, s.data.len() as i64) as usize;
    if !result.is_null() {
        unsafe { *result = s.pos as i64 };
    }
    K_RESULT_OK
}
unsafe extern "system" fn bs_tell(this: *mut c_void, pos: *mut i64) -> TResult {
    let s = unsafe { &*(this as *const MemoryBStream) };
    if !pos.is_null() {
        unsafe { *pos = s.pos as i64 };
    }
    K_RESULT_OK
}

static MEMORY_BSTREAM_VTBL: IBStreamVtbl = IBStreamVtbl {
    base: FUnknownVtbl { query_interface: bs_qi, add_ref: pq_ref, release: pq_ref },
    read: bs_read,
    write: bs_write,
    seek: bs_seek,
    tell: bs_tell,
};

// Standard Steinberg VST3 ProcessContext layout
#[repr(C)]
struct Vst3ProcessContext {
    state: u32,
    sample_rate: f64,
    project_time_samples: i64,
    system_time: i64,
    continous_time_samples: i64,
    project_time_music: f64,
    bar_position_music: f64,
    cycle_start_music: f64,
    cycle_end_music: f64,
    tempo: f64,
    time_sig_numerator: i32,
    time_sig_denominator: i32,
    chord_key_note: u8,
    chord_root_note: u8,
    chord_mask: i16,
    smpte_offset_subframes: i32,
    frame_rate_fps: u32,
    frame_rate_flags: u32,
    samples_to_next_clock: i32,
}

fn decode_utf16_z(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().to_string()
}

fn resolve_vst3_binary(path: &Path) -> Result<PathBuf, String> {
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    #[cfg(target_os = "linux")]
    let sub = path.join("Contents").join("x86_64-linux");
    #[cfg(target_os = "windows")]
    let sub = path.join("Contents").join("x86_64-win");
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let sub = path.join("Contents");

    if let Ok(entries) = std::fs::read_dir(&sub) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_file() {
                let low = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                #[cfg(target_os = "linux")]
                if low.ends_with(".so") || low.ends_with(".vst3") {
                    return Ok(p);
                }
                #[cfg(target_os = "windows")]
                if low.ends_with(".vst3") || low.ends_with(".dll") {
                    return Ok(p);
                }
            }
        }
    }
    Err("VST3 BINARY NOT FOUND IN BUNDLE".to_string())
}

struct Vst3Plugin {
    lib: Arc<Library>,
    _host_app: Box<StaticHostApp>,
    _comp_handler: Box<HostComponentHandler>,
    gui_edits: Arc<Mutex<Vec<(u32, f64)>>>,
    empty_events: Box<StaticEmptyEventList>,
    out_param_changes: Box<ParamChangesBox>,
    component: *mut c_void,
    processor: *mut c_void,
    controller: *mut c_void,
    controller_is_separate: bool,
    comp_cp: *mut c_void,
    ctrl_cp: *mut c_void,
    name: String,
    path: String,
    params_meta: Vec<VstParamInfo>,
    pending_changes: Box<ParamChangesBox>,
    in_ch_count: i32,
    out_ch_count: i32,
    sample_rate: f64,
    samples_processed: i64,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
}

unsafe impl Send for Vst3Plugin {}

impl Vst3Plugin {
    fn load(path: &Path, fallback_name: &str, sample_rate: f32, max_block: usize) -> Result<Self, String> {
        #[cfg(target_os = "windows")]
        let _wgl_guard = {
            ensure_win32_ole_initialized();
            win32_gui::WglContextGuard::save_and_detach()
        };

        let bin = resolve_vst3_binary(path)?;
        #[cfg(target_os = "windows")]
        let lib = {
            if let Some(parent) = bin.parent() {
                win32_gui::set_dll_dir(Some(parent));
            }
            let res = unsafe { Library::new(&bin) }.map_err(|e| format!("VST3 LOAD ERR: {}", e));
            win32_gui::set_dll_dir(None);
            res?
        };
        #[cfg(not(target_os = "windows"))]
        let lib = unsafe { Library::new(&bin) }.map_err(|e| format!("VST3 LOAD ERR: {}", e))?;

        unsafe {
            #[cfg(target_os = "linux")]
            if let Ok(mod_entry) = lib.get::<unsafe extern "C" fn(*mut c_void) -> bool>(b"ModuleEntry\0") {
                let _ = mod_entry(std::ptr::null_mut());
            }
            #[cfg(target_os = "windows")]
            if let Ok(init_dll) = lib.get::<unsafe extern "system" fn() -> bool>(b"InitDll\0") {
                let _ = init_dll();
            }
        }

        let get_factory: Symbol<unsafe extern "system" fn() -> *mut c_void> = unsafe {
            lib.get(b"GetPluginFactory\0")
        }
        .map_err(|_| "NO GetPluginFactory IN VST3".to_string())?;

        let factory = unsafe { get_factory() };
        if factory.is_null() {
            return Err("VST3 FACTORY NULL".to_string());
        }

        let mut host_app = Box::new(StaticHostApp { vtbl: &HOST_APP_VTBL });
        let host_ptr = &mut *host_app as *mut StaticHostApp as *mut c_void;
        let gui_edits = Arc::new(Mutex::new(Vec::<(u32, f64)>::with_capacity(32)));
        let mut comp_handler = Box::new(HostComponentHandler {
            vtbl: &COMPONENT_HANDLER_VTBL,
            edits: gui_edits.clone(),
        });
        let comp_handler_ptr = &mut *comp_handler as *mut HostComponentHandler as *mut c_void;

        let (
            component,
            processor,
            controller,
            controller_is_separate,
            comp_cp,
            ctrl_cp,
            plugin_name,
            params_meta,
            in_ch_count,
            out_ch_count,
        ) = unsafe {
            let f_vtbl = &**(factory as *const *const IPluginFactoryVtbl);
            let n_classes = (f_vtbl.count_classes)(factory).max(0);
            let mut chosen_cid: Option<[u8; 16]> = None;
            let mut chosen_name = fallback_name.to_string();

            for i in 0..n_classes {
                let mut info: PClassInfo = std::mem::zeroed();
                if (f_vtbl.get_class_info)(factory, i, &mut info) == K_RESULT_OK {
                    let cat = CStr::from_ptr(info.category.as_ptr() as *const c_char)
                        .to_str()
                        .unwrap_or("");
                    if cat == "Audio Module Class" {
                        chosen_cid = Some(info.cid);
                        let nm = CStr::from_ptr(info.name.as_ptr() as *const c_char)
                            .to_str()
                            .unwrap_or("")
                            .trim();
                        if !nm.is_empty() {
                            chosen_name = nm.to_string();
                        }
                        break;
                    }
                }
            }

            let Some(cid) = chosen_cid else {
                (f_vtbl.base.release)(factory);
                return Err("NO AUDIO MODULE IN VST3".to_string());
            };

            let mut component: *mut c_void = std::ptr::null_mut();
            let res = (f_vtbl.create_instance)(factory, &cid, &IID_ICOMPONENT, &mut component);
            if res != K_RESULT_OK || component.is_null() {
                (f_vtbl.base.release)(factory);
                return Err("VST3 CREATE INSTANCE FAILED".to_string());
            }

            let c_vtbl = &**(component as *const *const IComponentVtbl);
            let _ = (c_vtbl.initialize)(component, host_ptr);

            let mut processor: *mut c_void = std::ptr::null_mut();
            let p_res = (c_vtbl.base.query_interface)(component, &IID_IAUDIO_PROCESSOR, &mut processor);
            if p_res != K_RESULT_OK || processor.is_null() {
                let _ = (c_vtbl.terminate)(component);
                (c_vtbl.base.release)(component);
                (f_vtbl.base.release)(factory);
                return Err("VST3 NO AUDIO PROCESSOR".to_string());
            }

            // Try unified component+controller first; fall back to separate EditController class
            let mut controller: *mut c_void = std::ptr::null_mut();
            let mut separate = false;
            if (c_vtbl.base.query_interface)(component, &IID_IEDIT_CONTROLLER, &mut controller) != K_RESULT_OK
                || controller.is_null()
            {
                let mut ctrl_cid = [0u8; 16];
                if (c_vtbl.get_controller_class_id)(component, &mut ctrl_cid) == K_RESULT_OK {
                    let mut c_obj: *mut c_void = std::ptr::null_mut();
                    if (f_vtbl.create_instance)(factory, &ctrl_cid, &IID_IEDIT_CONTROLLER, &mut c_obj) == K_RESULT_OK
                        && !c_obj.is_null()
                    {
                        let ec_vtbl = &**(c_obj as *const *const IEditControllerVtbl);
                        let _ = (ec_vtbl.initialize)(c_obj, host_ptr);
                        controller = c_obj;
                        separate = true;
                    }
                }
            }

            // Attach IComponentHandler so GUI knob tweaks reach the audio processor
            if !controller.is_null() {
                let ec_vtbl = &**(controller as *const *const IEditControllerVtbl);
                let _ = (ec_vtbl.set_component_handler)(controller, comp_handler_ptr);
            }

            // Connect IComponent <-> IEditController via IConnectionPoint if separate
            let mut comp_cp: *mut c_void = std::ptr::null_mut();
            let mut ctrl_cp: *mut c_void = std::ptr::null_mut();
            if separate && !controller.is_null() {
                let r1 = (c_vtbl.base.query_interface)(component, &IID_ICONNECTION_POINT, &mut comp_cp);
                let ec_vtbl = &**(controller as *const *const IEditControllerVtbl);
                let r2 = (ec_vtbl.base.query_interface)(controller, &IID_ICONNECTION_POINT, &mut ctrl_cp);
                if r1 == K_RESULT_OK && r2 == K_RESULT_OK && !comp_cp.is_null() && !ctrl_cp.is_null() {
                    let cp1 = &**(comp_cp as *const *const IConnectionPointVtbl);
                    let cp2 = &**(ctrl_cp as *const *const IConnectionPointVtbl);
                    let _ = (cp1.connect)(comp_cp, ctrl_cp);
                    let _ = (cp2.connect)(ctrl_cp, comp_cp);
                }
                // Sync component initial state to separate EditController via IBStream
                let mut stream = MemoryBStream {
                    vtbl: &MEMORY_BSTREAM_VTBL,
                    data: Vec::new(),
                    pos: 0,
                };
                let sp = &mut stream as *mut MemoryBStream as *mut c_void;
                if (c_vtbl.get_state)(component, sp) == K_RESULT_OK && !stream.data.is_empty() {
                    stream.pos = 0;
                    let ec_vtbl = &**(controller as *const *const IEditControllerVtbl);
                    let _ = (ec_vtbl.set_component_state)(controller, sp);
                }
            }

            // Negotiate bus arrangements: deactivate auxiliary/sidechain buses first, then Stereo->Stereo -> Mono->Stereo -> Mono->Mono
            let num_in_buses = (c_vtbl.get_bus_count)(component, 0, 0).max(0);
            let num_out_buses = (c_vtbl.get_bus_count)(component, 0, 1).max(0);
            for b in 1..num_in_buses {
                let _ = (c_vtbl.activate_bus)(component, 0, 0, b, 0);
            }
            for b in 1..num_out_buses {
                let _ = (c_vtbl.activate_bus)(component, 0, 1, b, 0);
            }

            let p_vtbl = &**(processor as *const *const IAudioProcessorVtbl);
            let mut in_ch_count = if num_in_buses > 0 { 2i32 } else { 0i32 };
            let mut out_ch_count = 2i32;
            let mut stereo_in: [u64; 1] = [0x3];
            let mut stereo_out: [u64; 1] = [0x3];
            if num_in_buses > 0 && num_out_buses > 0 {
                if (p_vtbl.set_bus_arrangements)(processor, stereo_in.as_mut_ptr(), 1, stereo_out.as_mut_ptr(), 1)
                    != K_RESULT_OK
                {
                    let mut mono_in: [u64; 1] = [0x4];
                    if (p_vtbl.set_bus_arrangements)(processor, mono_in.as_mut_ptr(), 1, stereo_out.as_mut_ptr(), 1)
                        == K_RESULT_OK
                    {
                        in_ch_count = 1;
                        out_ch_count = 2;
                    } else {
                        let mut mono_out: [u64; 1] = [0x4];
                        if (p_vtbl.set_bus_arrangements)(processor, mono_in.as_mut_ptr(), 1, mono_out.as_mut_ptr(), 1)
                            == K_RESULT_OK
                        {
                            in_ch_count = 1;
                            out_ch_count = 1;
                        }
                    }
                }
            }
            let mut setup = ProcessSetup {
                process_mode: 0,         // kRealtime
                symbolic_sample_size: 0, // kSample32
                max_samples_per_block: max_block.clamp(64, 4096) as i32,
                sample_rate: sample_rate as f64,
            };
            let _ = (p_vtbl.setup_processing)(processor, &mut setup);
            if num_in_buses > 0 {
                let _ = (c_vtbl.activate_bus)(component, 0, 0, 0, 1); // Audio Input 0
            }
            if num_out_buses > 0 {
                let _ = (c_vtbl.activate_bus)(component, 0, 1, 0, 1); // Audio Output 0
            }
            let _ = (c_vtbl.set_active)(component, 1);
            let _ = (p_vtbl.set_processing)(processor, 1);

            // Enumerate parameters from controller
            let mut params_meta = Vec::new();
            if !controller.is_null() {
                let ec_vtbl = &**(controller as *const *const IEditControllerVtbl);
                let pcnt = (ec_vtbl.get_parameter_count)(controller).max(0).min(256);
                for i in 0..pcnt {
                    let mut pinfo: Vst3ParameterInfo = std::mem::zeroed();
                    if (ec_vtbl.get_parameter_info)(controller, i, &mut pinfo) == K_RESULT_OK {
                        // Skip hidden (1 << 4) or read-only (1 << 1)
                        if (pinfo.flags & (1 << 4)) != 0 || (pinfo.flags & (1 << 1)) != 0 {
                            continue;
                        }
                        let title = decode_utf16_z(&pinfo.title);
                        let unit = decode_utf16_z(&pinfo.units);
                        let val = (ec_vtbl.get_param_normalized)(controller, pinfo.id).clamp(0.0, 1.0) as f32;
                        params_meta.push(VstParamInfo {
                            id: pinfo.id,
                            name: if title.is_empty() { format!("PARAM {}", i + 1) } else { title },
                            unit,
                            value: val,
                            default_value: pinfo.default_normalized_value.clamp(0.0, 1.0) as f32,
                        });
                    }
                }
            }

            (f_vtbl.base.release)(factory);
            (
                component,
                processor,
                controller,
                separate,
                comp_cp,
                ctrl_cp,
                chosen_name,
                params_meta,
                in_ch_count,
                out_ch_count,
            )
        };

        let block = max_block.clamp(64, 4096);
        Ok(Self {
            lib: Arc::new(lib),
            _host_app: host_app,
            _comp_handler: comp_handler,
            gui_edits,
            empty_events: Box::new(StaticEmptyEventList { vtbl: &EMPTY_EVENT_LIST_VTBL }),
            out_param_changes: Box::new(ParamChangesBox {
                vtbl: &PARAM_CHANGES_VTBL,
                queues: Vec::new(),
            }),
            component,
            processor,
            controller,
            controller_is_separate,
            comp_cp,
            ctrl_cp,
            name: plugin_name,
            path: path.to_string_lossy().to_string(),
            params_meta,
            pending_changes: Box::new(ParamChangesBox {
                vtbl: &PARAM_CHANGES_VTBL,
                queues: Vec::with_capacity(32),
            }),
            in_ch_count,
            out_ch_count,
            sample_rate: sample_rate as f64,
            samples_processed: 0,
            in_l: vec![0.0; block],
            in_r: vec![0.0; block],
            out_l: vec![0.0; block],
            out_r: vec![0.0; block],
        })
    }
}

impl VstProcessor for Vst3Plugin {
    fn name(&self) -> &str {
        &self.name
    }

    fn format(&self) -> VstFormat {
        VstFormat::Vst3
    }

    fn path(&self) -> &str {
        &self.path
    }

    fn editor_handle(&self) -> Option<VstEditorHandle> {
        if self.controller.is_null() {
            return None;
        }
        Some(VstEditorHandle {
            kind: VstFormat::Vst3,
            title: self.name.clone(),
            open_flag: Arc::new(AtomicBool::new(false)),
            raw_handle: self.controller as usize,
            _lib: self.lib.clone(),
        })
    }

    fn params(&self) -> Vec<VstParamInfo> {
        self.params_meta.clone()
    }

    fn set_param(&mut self, param_idx: usize, value: f32) {
        let Some(meta) = self.params_meta.get_mut(param_idx) else {
            return;
        };
        let v = value.clamp(0.0, 1.0);
        meta.value = v;
        let pid = meta.id;
        unsafe {
            if !self.controller.is_null() {
                let ec_vtbl = &**(self.controller as *const *const IEditControllerVtbl);
                let _ = (ec_vtbl.set_param_normalized)(self.controller, pid, v as f64);
            }
        }
        // Queue change for audio processor's next process() call
        if let Some(q) = self.pending_changes.queues.iter_mut().find(|q| q.param_id == pid) {
            q.value = v as f64;
        } else if self.pending_changes.queues.len() < 32 {
            self.pending_changes.queues.push(SingleParamQueue {
                vtbl: &PARAM_QUEUE_VTBL,
                param_id: pid,
                value: v as f64,
            });
        }
    }

    fn process_stereo(&mut self, buf_l: &mut [f32], buf_r: &mut [f32]) {
        let n = buf_l.len().min(buf_r.len());
        if n == 0 {
            return;
        }
        if n > self.in_l.len() {
            self.in_l.resize(n, 0.0);
            self.in_r.resize(n, 0.0);
            self.out_l.resize(n, 0.0);
            self.out_r.resize(n, 0.0);
        }
        // Drain any parameter edits coming from the native plugin GUI (non-blocking)
        if let Ok(mut edits) = self.gui_edits.try_lock() {
            for (pid, val) in edits.drain(..) {
                if let Some(q) = self.pending_changes.queues.iter_mut().find(|q| q.param_id == pid) {
                    q.value = val;
                } else if self.pending_changes.queues.len() < 64 {
                    self.pending_changes.queues.push(SingleParamQueue {
                        vtbl: &PARAM_QUEUE_VTBL,
                        param_id: pid,
                        value: val,
                    });
                }
            }
        }

        if self.in_ch_count == 1 {
            for i in 0..n {
                self.in_l[i] = 0.5 * (buf_l[i] + buf_r[i]);
            }
        } else {
            self.in_l[..n].copy_from_slice(&buf_l[..n]);
            self.in_r[..n].copy_from_slice(&buf_r[..n]);
        }
        self.out_l[..n].fill(0.0);
        self.out_r[..n].fill(0.0);

        let mut in_ptrs = [self.in_l.as_mut_ptr(), self.in_r.as_mut_ptr()];
        let mut out_ptrs = [self.out_l.as_mut_ptr(), self.out_r.as_mut_ptr()];
        let mut in_bus = AudioBusBuffers {
            num_channels: self.in_ch_count,
            silence_flags: 0,
            channel_buffers_32: in_ptrs.as_mut_ptr(),
        };
        let mut out_bus = AudioBusBuffers {
            num_channels: self.out_ch_count,
            silence_flags: 0,
            channel_buffers_32: out_ptrs.as_mut_ptr(),
        };
        let changes_ptr = &mut *self.pending_changes as *mut ParamChangesBox as *mut c_void;
        let out_changes_ptr = &mut *self.out_param_changes as *mut ParamChangesBox as *mut c_void;
        let ev_ptr = &mut *self.empty_events as *mut StaticEmptyEventList as *mut c_void;
        let mut pctx = Vst3ProcessContext {
            state: (1 << 1) | (1 << 10) | (1 << 13), // kPlaying | kTempoValid | kTimeSigValid
            sample_rate: self.sample_rate,
            project_time_samples: self.samples_processed,
            system_time: 0,
            continous_time_samples: self.samples_processed,
            project_time_music: (self.samples_processed as f64 / self.sample_rate.max(1.0)) * 2.0,
            bar_position_music: 0.0,
            cycle_start_music: 0.0,
            cycle_end_music: 4.0,
            tempo: 120.0,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            chord_key_note: 0,
            chord_root_note: 0,
            chord_mask: 0,
            smpte_offset_subframes: 0,
            frame_rate_fps: 30,
            frame_rate_flags: 0,
            samples_to_next_clock: 0,
        };
        let mut data = ProcessData {
            process_mode: 0,
            symbolic_sample_size: 0,
            num_samples: n as i32,
            num_inputs: if self.in_ch_count > 0 { 1 } else { 0 },
            num_outputs: 1,
            inputs: if self.in_ch_count > 0 { &mut in_bus } else { std::ptr::null_mut() },
            outputs: &mut out_bus,
            input_parameter_changes: changes_ptr,
            output_parameter_changes: out_changes_ptr,
            input_events: ev_ptr,
            output_events: ev_ptr,
            process_context: &mut pctx as *mut Vst3ProcessContext as *mut c_void,
        };

        unsafe {
            let p_vtbl = &**(self.processor as *const *const IAudioProcessorVtbl);
            let _ = (p_vtbl.process)(self.processor, &mut data);
        }
        self.pending_changes.queues.clear();
        self.samples_processed = self.samples_processed.wrapping_add(n as i64);

        for i in 0..n {
            let l = self.out_l[i];
            let r = if self.out_ch_count == 1 { l } else { self.out_r[i] };
            buf_l[i] = if l.is_finite() { l.clamp(-2.0, 2.0) } else { 0.0 };
            buf_r[i] = if r.is_finite() { r.clamp(-2.0, 2.0) } else { 0.0 };
        }
    }
}

impl Drop for Vst3Plugin {
    fn drop(&mut self) {
        unsafe {
            if !self.processor.is_null() {
                let p_vtbl = &**(self.processor as *const *const IAudioProcessorVtbl);
                let _ = (p_vtbl.set_processing)(self.processor, 0);
                (p_vtbl.base.release)(self.processor);
            }
            if !self.comp_cp.is_null() && !self.ctrl_cp.is_null() {
                let cp1 = &**(self.comp_cp as *const *const IConnectionPointVtbl);
                let cp2 = &**(self.ctrl_cp as *const *const IConnectionPointVtbl);
                let _ = (cp1.disconnect)(self.comp_cp, self.ctrl_cp);
                let _ = (cp2.disconnect)(self.ctrl_cp, self.comp_cp);
            }
            if !self.comp_cp.is_null() {
                let cp1 = &**(self.comp_cp as *const *const IConnectionPointVtbl);
                (cp1.base.release)(self.comp_cp);
            }
            if !self.ctrl_cp.is_null() {
                let cp2 = &**(self.ctrl_cp as *const *const IConnectionPointVtbl);
                (cp2.base.release)(self.ctrl_cp);
            }
            if !self.controller.is_null() {
                let ec_vtbl = &**(self.controller as *const *const IEditControllerVtbl);
                let _ = (ec_vtbl.set_component_handler)(self.controller, std::ptr::null_mut());
                if self.controller_is_separate {
                    let _ = (ec_vtbl.terminate)(self.controller);
                }
                (ec_vtbl.base.release)(self.controller);
            }
            if !self.component.is_null() {
                let c_vtbl = &**(self.component as *const *const IComponentVtbl);
                let _ = (c_vtbl.set_active)(self.component, 0);
                let _ = (c_vtbl.terminate)(self.component);
                (c_vtbl.base.release)(self.component);
            }
        }
    }
}


// ============================================================================
// CLAP 1.x C-ABI Host (Linux + Windows, Audio + Params + Native Floating GUI)
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy)]
struct ClapVersion {
    major: u32,
    minor: u32,
    revision: u32,
}

#[repr(C)]
struct ClapPluginEntry {
    clap_version: ClapVersion,
    init: Option<unsafe extern "C" fn(*const c_char) -> bool>,
    deinit: Option<unsafe extern "C" fn()>,
    get_factory: Option<unsafe extern "C" fn(*const c_char) -> *const c_void>,
}

#[repr(C)]
struct ClapPluginDescriptor {
    clap_version: ClapVersion,
    id: *const c_char,
    name: *const c_char,
    vendor: *const c_char,
    url: *const c_char,
    manual_url: *const c_char,
    support_url: *const c_char,
    version: *const c_char,
    description: *const c_char,
    features: *const *const c_char,
}

#[repr(C)]
struct ClapPluginFactory {
    get_plugin_count: Option<unsafe extern "C" fn(*const ClapPluginFactory) -> u32>,
    get_plugin_descriptor:
        Option<unsafe extern "C" fn(*const ClapPluginFactory, u32) -> *const ClapPluginDescriptor>,
    create_plugin: Option<
        unsafe extern "C" fn(
            *const ClapPluginFactory,
            *const ClapHost,
            *const c_char,
        ) -> *const ClapPluginRaw,
    >,
}

#[repr(C)]
struct ClapHost {
    clap_version: ClapVersion,
    host_data: *mut c_void,
    name: *const c_char,
    vendor: *const c_char,
    url: *const c_char,
    version: *const c_char,
    get_extension: Option<unsafe extern "C" fn(*const ClapHost, *const c_char) -> *const c_void>,
    request_restart: Option<unsafe extern "C" fn(*const ClapHost)>,
    request_process: Option<unsafe extern "C" fn(*const ClapHost)>,
    request_callback: Option<unsafe extern "C" fn(*const ClapHost)>,
}

#[repr(C)]
struct ClapPluginRaw {
    desc: *const ClapPluginDescriptor,
    plugin_data: *mut c_void,
    init: Option<unsafe extern "C" fn(*const ClapPluginRaw) -> bool>,
    destroy: Option<unsafe extern "C" fn(*const ClapPluginRaw)>,
    activate: Option<unsafe extern "C" fn(*const ClapPluginRaw, f64, u32, u32) -> bool>,
    deactivate: Option<unsafe extern "C" fn(*const ClapPluginRaw)>,
    start_processing: Option<unsafe extern "C" fn(*const ClapPluginRaw) -> bool>,
    stop_processing: Option<unsafe extern "C" fn(*const ClapPluginRaw)>,
    reset: Option<unsafe extern "C" fn(*const ClapPluginRaw)>,
    process: Option<unsafe extern "C" fn(*const ClapPluginRaw, *const ClapProcess) -> i32>,
    get_extension: Option<unsafe extern "C" fn(*const ClapPluginRaw, *const c_char) -> *const c_void>,
    on_main_thread: Option<unsafe extern "C" fn(*const ClapPluginRaw)>,
}

#[repr(C)]
struct ClapAudioBuffer {
    data32: *mut *mut f32,
    data64: *mut *mut f64,
    channel_count: u32,
    latency: u32,
    constant_mask: u64,
}

#[repr(C)]
struct ClapEventHeader {
    size: u32,
    time: u32,
    space_id: u16,
    event_type: u16,
    flags: u32,
}

#[repr(C)]
struct ClapEventParamValue {
    header: ClapEventHeader,
    param_id: u32,
    cookie: *mut c_void,
    note_id: i32,
    port_index: i16,
    channel: i16,
    key: i16,
    value: f64,
}

#[repr(C)]
struct ClapInputEvents {
    ctx: *mut c_void,
    size: Option<unsafe extern "C" fn(*const ClapInputEvents) -> u32>,
    get: Option<unsafe extern "C" fn(*const ClapInputEvents, u32) -> *const ClapEventHeader>,
}

#[repr(C)]
struct ClapOutputEvents {
    ctx: *mut c_void,
    try_push: Option<unsafe extern "C" fn(*const ClapOutputEvents, *const ClapEventHeader) -> bool>,
}

#[repr(C)]
struct ClapProcess {
    steady_time: i64,
    frames_count: u32,
    transport: *const c_void,
    audio_inputs: *const ClapAudioBuffer,
    audio_outputs: *mut ClapAudioBuffer,
    audio_inputs_count: u32,
    audio_outputs_count: u32,
    in_events: *const ClapInputEvents,
    out_events: *const ClapOutputEvents,
}

#[repr(C)]
struct ClapParamInfo {
    id: u32,
    flags: u32,
    cookie: *mut c_void,
    name: [u8; 256],
    module: [u8; 1024],
    min_value: f64,
    max_value: f64,
    default_value: f64,
}

#[repr(C)]
struct ClapPluginParams {
    count: Option<unsafe extern "C" fn(*const ClapPluginRaw) -> u32>,
    get_info: Option<unsafe extern "C" fn(*const ClapPluginRaw, u32, *mut ClapParamInfo) -> bool>,
    get_value: Option<unsafe extern "C" fn(*const ClapPluginRaw, u32, *mut f64) -> bool>,
    value_to_text:
        Option<unsafe extern "C" fn(*const ClapPluginRaw, u32, f64, *mut c_char, u32) -> bool>,
    text_to_value:
        Option<unsafe extern "C" fn(*const ClapPluginRaw, u32, *const c_char, *mut f64) -> bool>,
    flush: Option<
        unsafe extern "C" fn(*const ClapPluginRaw, *const ClapInputEvents, *const ClapOutputEvents),
    >,
}

#[repr(C)]
struct ClapWindow {
    api: *const c_char,
    handle: usize, // X11 Window (u64/c_ulong) or Win32 HWND (*mut c_void)
}

#[repr(C)]
struct ClapPluginGui {
    is_api_supported: Option<unsafe extern "C" fn(*const ClapPluginRaw, *const c_char, bool) -> bool>,
    get_preferred_api:
        Option<unsafe extern "C" fn(*const ClapPluginRaw, *mut *const c_char, *mut bool) -> bool>,
    create: Option<unsafe extern "C" fn(*const ClapPluginRaw, *const c_char, bool) -> bool>,
    destroy: Option<unsafe extern "C" fn(*const ClapPluginRaw)>,
    set_scale: Option<unsafe extern "C" fn(*const ClapPluginRaw, f64) -> bool>,
    get_size: Option<unsafe extern "C" fn(*const ClapPluginRaw, *mut u32, *mut u32) -> bool>,
    can_resize: Option<unsafe extern "C" fn(*const ClapPluginRaw) -> bool>,
    get_resize_hints: Option<unsafe extern "C" fn(*const ClapPluginRaw, *mut c_void) -> bool>,
    adjust_size: Option<unsafe extern "C" fn(*const ClapPluginRaw, *mut u32, *mut u32) -> bool>,
    set_size: Option<unsafe extern "C" fn(*const ClapPluginRaw, u32, u32) -> bool>,
    set_parent: Option<unsafe extern "C" fn(*const ClapPluginRaw, *const ClapWindow) -> bool>,
    set_transient: Option<unsafe extern "C" fn(*const ClapPluginRaw, *const ClapWindow) -> bool>,
    suggest_title: Option<unsafe extern "C" fn(*const ClapPluginRaw, *const c_char)>,
    show: Option<unsafe extern "C" fn(*const ClapPluginRaw) -> bool>,
    hide: Option<unsafe extern "C" fn(*const ClapPluginRaw) -> bool>,
}

#[repr(C)]
struct ClapHostGui {
    resize_hints_changed: Option<unsafe extern "C" fn(*const ClapHost)>,
    request_resize: Option<unsafe extern "C" fn(*const ClapHost, u32, u32) -> bool>,
    request_show: Option<unsafe extern "C" fn(*const ClapHost) -> bool>,
    request_hide: Option<unsafe extern "C" fn(*const ClapHost) -> bool>,
    closed: Option<unsafe extern "C" fn(*const ClapHost, bool)>,
}

unsafe extern "C" fn clap_hg_hints(_: *const ClapHost) {}
unsafe extern "C" fn clap_hg_resize(_: *const ClapHost, _: u32, _: u32) -> bool { true }
unsafe extern "C" fn clap_hg_show(_: *const ClapHost) -> bool { true }
unsafe extern "C" fn clap_hg_hide(_: *const ClapHost) -> bool { true }
unsafe extern "C" fn clap_hg_closed(_: *const ClapHost, _: bool) {}

static CLAP_HOST_GUI: ClapHostGui = ClapHostGui {
    resize_hints_changed: Some(clap_hg_hints),
    request_resize: Some(clap_hg_resize),
    request_show: Some(clap_hg_show),
    request_hide: Some(clap_hg_hide),
    closed: Some(clap_hg_closed),
};

unsafe extern "C" fn clap_host_get_ext(_: *const ClapHost, ext_id: *const c_char) -> *const c_void {
    if ext_id.is_null() {
        return std::ptr::null();
    }
    if let Ok(s) = unsafe { CStr::from_ptr(ext_id).to_str() } {
        if s == "clap.gui" {
            return &CLAP_HOST_GUI as *const ClapHostGui as *const c_void;
        }
    }
    std::ptr::null()
}
unsafe extern "C" fn clap_host_noop(_: *const ClapHost) {}

unsafe extern "C" fn clap_in_events_size(list: *const ClapInputEvents) -> u32 {
    if list.is_null() {
        return 0;
    }
    let ctx = unsafe { (*list).ctx as *const Vec<ClapEventParamValue> };
    if ctx.is_null() { 0 } else { unsafe { (*ctx).len() as u32 } }
}

unsafe extern "C" fn clap_in_events_get(
    list: *const ClapInputEvents,
    index: u32,
) -> *const ClapEventHeader {
    if list.is_null() {
        return std::ptr::null();
    }
    let ctx = unsafe { (*list).ctx as *const Vec<ClapEventParamValue> };
    if ctx.is_null() {
        return std::ptr::null();
    }
    let v = unsafe { &*ctx };
    v.get(index as usize)
        .map(|e| &e.header as *const ClapEventHeader)
        .unwrap_or(std::ptr::null())
}

unsafe extern "C" fn clap_out_events_push(
    _: *const ClapOutputEvents,
    _: *const ClapEventHeader,
) -> bool {
    true
}

struct ClapParamRange {
    id: u32,
    cookie: *mut c_void,
    min_val: f64,
    max_val: f64,
}

struct ClapPlugin {
    lib: Arc<Library>,
    entry: *const ClapPluginEntry,
    _host: Box<ClapHost>,
    plugin: *const ClapPluginRaw,
    has_gui: bool,
    name: String,
    path: String,
    params_meta: Vec<VstParamInfo>,
    param_ranges: Vec<ClapParamRange>,
    pending_events: Vec<ClapEventParamValue>,
    steady_time: i64,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    out_l: Vec<f32>,
    out_r: Vec<f32>,
}

unsafe impl Send for ClapPlugin {}

impl ClapPlugin {
    fn load(path: &Path, fallback_name: &str, sample_rate: f32, max_block: usize) -> Result<Self, String> {
        let lib = unsafe { Library::new(path) }.map_err(|e| format!("CLAP LOAD ERR: {}", e))?;
        let entry_sym: Symbol<*const ClapPluginEntry> = unsafe { lib.get(b"clap_entry\0") }
            .map_err(|_| "NO clap_entry IN CLAP PLUGIN".to_string())?;
        let entry: *const ClapPluginEntry = *entry_sym;
        if entry.is_null() {
            return Err("CLAP ENTRY NULL".to_string());
        }

        let path_c = std::ffi::CString::new(path.to_string_lossy().as_bytes())
            .unwrap_or_else(|_| std::ffi::CString::new("").unwrap());
        unsafe {
            if let Some(init_fn) = (*entry).init {
                if !init_fn(path_c.as_ptr()) {
                    return Err("CLAP ENTRY INIT FAILED".to_string());
                }
            }
        }

        let factory_ptr = unsafe {
            (*entry)
                .get_factory
                .map(|f| f(b"clap.plugin-factory\0".as_ptr() as *const c_char))
                .unwrap_or(std::ptr::null())
        };
        if factory_ptr.is_null() {
            return Err("CLAP FACTORY NULL".to_string());
        }
        let factory = factory_ptr as *const ClapPluginFactory;

        let host = Box::new(ClapHost {
            clap_version: ClapVersion { major: 1, minor: 2, revision: 0 },
            host_data: std::ptr::null_mut(),
            name: b"fihhlab\0".as_ptr() as *const c_char,
            vendor: b"fihhlab\0".as_ptr() as *const c_char,
            url: b"https://fihhlab.local\0".as_ptr() as *const c_char,
            version: b"0.6.8\0".as_ptr() as *const c_char,
            get_extension: Some(clap_host_get_ext),
            request_restart: Some(clap_host_noop),
            request_process: Some(clap_host_noop),
            request_callback: Some(clap_host_noop),
        });

        let block = max_block.clamp(64, 4096);
        let (plugin, plugin_name, params_meta, param_ranges, has_gui) = unsafe {
            let count = (*factory).get_plugin_count.map(|f| f(factory)).unwrap_or(0);
            if count == 0 {
                return Err("NO PLUGINS IN CLAP".to_string());
            }
            let desc = (*factory)
                .get_plugin_descriptor
                .map(|f| f(factory, 0))
                .unwrap_or(std::ptr::null());
            if desc.is_null() || (*desc).id.is_null() {
                return Err("CLAP DESCRIPTOR NULL".to_string());
            }
            let mut pname = fallback_name.to_string();
            if !(*desc).name.is_null() {
                if let Ok(s) = CStr::from_ptr((*desc).name).to_str() {
                    let t = s.trim();
                    if !t.is_empty() {
                        pname = t.to_string();
                    }
                }
            }
            let plugin = (*factory)
                .create_plugin
                .map(|f| f(factory, &*host as *const ClapHost, (*desc).id))
                .unwrap_or(std::ptr::null());
            if plugin.is_null() {
                return Err("CLAP CREATE PLUGIN FAILED".to_string());
            }
            if let Some(init_fn) = (*plugin).init {
                if !init_fn(plugin) {
                    if let Some(d) = (*plugin).destroy {
                        d(plugin);
                    }
                    return Err("CLAP PLUGIN INIT FAILED".to_string());
                }
            }
            if let Some(act_fn) = (*plugin).activate {
                let _ = act_fn(plugin, sample_rate as f64, 1, block as u32);
            }
            if let Some(start_fn) = (*plugin).start_processing {
                let _ = start_fn(plugin);
            }

            // Enumerate parameters via clap.params
            let mut params_meta = Vec::new();
            let mut param_ranges = Vec::new();
            if let Some(get_ext) = (*plugin).get_extension {
                let p_ext = get_ext(plugin, b"clap.params\0".as_ptr() as *const c_char)
                    as *const ClapPluginParams;
                if !p_ext.is_null() {
                    let pcnt = (*p_ext).count.map(|f| f(plugin)).unwrap_or(0).min(256);
                    for i in 0..pcnt {
                        let mut pinfo: ClapParamInfo = std::mem::zeroed();
                        if (*p_ext).get_info.map(|f| f(plugin, i, &mut pinfo)).unwrap_or(false) {
                            // Skip hidden (1 << 4) or read-only (1 << 5)
                            if (pinfo.flags & (1 << 4)) != 0 || (pinfo.flags & (1 << 5)) != 0 {
                                continue;
                            }
                            let nm = CStr::from_ptr(pinfo.name.as_ptr() as *const c_char)
                                .to_str()
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let span = (pinfo.max_value - pinfo.min_value).max(1e-6);
                            let mut cur = pinfo.default_value;
                            if let Some(gv) = (*p_ext).get_value {
                                let _ = gv(plugin, pinfo.id, &mut cur);
                            }
                            let norm = ((cur - pinfo.min_value) / span).clamp(0.0, 1.0) as f32;
                            let def_norm = ((pinfo.default_value - pinfo.min_value) / span)
                                .clamp(0.0, 1.0) as f32;
                            params_meta.push(VstParamInfo {
                                id: pinfo.id,
                                name: if nm.is_empty() { format!("PARAM {}", i + 1) } else { nm },
                                unit: String::new(),
                                value: norm,
                                default_value: def_norm,
                            });
                            param_ranges.push(ClapParamRange {
                                id: pinfo.id,
                                cookie: pinfo.cookie,
                                min_val: pinfo.min_value,
                                max_val: pinfo.max_value,
                            });
                        }
                    }
                }
            }

            let has_gui = (*plugin)
                .get_extension
                .map(|f| !f(plugin, b"clap.gui\0".as_ptr() as *const c_char).is_null())
                .unwrap_or(false);

            (plugin, pname, params_meta, param_ranges, has_gui)
        };

        Ok(Self {
            lib: Arc::new(lib),
            entry,
            _host: host,
            plugin,
            has_gui,
            name: plugin_name,
            path: path.to_string_lossy().to_string(),
            params_meta,
            param_ranges,
            pending_events: Vec::with_capacity(32),
            steady_time: 0,
            in_l: vec![0.0; block],
            in_r: vec![0.0; block],
            out_l: vec![0.0; block],
            out_r: vec![0.0; block],
        })
    }
}

impl VstProcessor for ClapPlugin {
    fn name(&self) -> &str { &self.name }
    fn format(&self) -> VstFormat { VstFormat::Clap }
    fn path(&self) -> &str { &self.path }
    fn params(&self) -> Vec<VstParamInfo> { self.params_meta.clone() }

    fn editor_handle(&self) -> Option<VstEditorHandle> {
        if !self.has_gui || self.plugin.is_null() {
            return None;
        }
        Some(VstEditorHandle {
            kind: VstFormat::Clap,
            title: self.name.clone(),
            open_flag: Arc::new(AtomicBool::new(false)),
            raw_handle: self.plugin as usize,
            _lib: self.lib.clone(),
        })
    }

    fn set_param(&mut self, param_idx: usize, value: f32) {
        let (Some(meta), Some(range)) = (
            self.params_meta.get_mut(param_idx),
            self.param_ranges.get(param_idx),
        ) else {
            return;
        };
        let norm = value.clamp(0.0, 1.0);
        meta.value = norm;
        let plain = range.min_val + (norm as f64) * (range.max_val - range.min_val);
        let ev = ClapEventParamValue {
            header: ClapEventHeader {
                size: std::mem::size_of::<ClapEventParamValue>() as u32,
                time: 0,
                space_id: 0, // CLAP_CORE_EVENT_SPACE_ID
                event_type: 5, // CLAP_EVENT_PARAM_VALUE
                flags: 0,
            },
            param_id: range.id,
            cookie: range.cookie,
            note_id: -1,
            port_index: -1,
            channel: -1,
            key: -1,
            value: plain,
        };
        if let Some(existing) = self.pending_events.iter_mut().find(|e| e.param_id == range.id) {
            existing.value = plain;
        } else if self.pending_events.len() < 64 {
            self.pending_events.push(ev);
        }
    }

    fn process_stereo(&mut self, buf_l: &mut [f32], buf_r: &mut [f32]) {
        let n = buf_l.len().min(buf_r.len());
        if n == 0 {
            return;
        }
        if n > self.in_l.len() {
            self.in_l.resize(n, 0.0);
            self.in_r.resize(n, 0.0);
            self.out_l.resize(n, 0.0);
            self.out_r.resize(n, 0.0);
        }
        self.in_l[..n].copy_from_slice(&buf_l[..n]);
        self.in_r[..n].copy_from_slice(&buf_r[..n]);
        self.out_l[..n].fill(0.0);
        self.out_r[..n].fill(0.0);

        let mut in_ptrs = [self.in_l.as_mut_ptr(), self.in_r.as_mut_ptr()];
        let mut out_ptrs = [self.out_l.as_mut_ptr(), self.out_r.as_mut_ptr()];
        let in_buf = ClapAudioBuffer {
            data32: in_ptrs.as_mut_ptr(),
            data64: std::ptr::null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let mut out_buf = ClapAudioBuffer {
            data32: out_ptrs.as_mut_ptr(),
            data64: std::ptr::null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let in_events = ClapInputEvents {
            ctx: &self.pending_events as *const Vec<ClapEventParamValue> as *mut c_void,
            size: Some(clap_in_events_size),
            get: Some(clap_in_events_get),
        };
        let out_events = ClapOutputEvents {
            ctx: std::ptr::null_mut(),
            try_push: Some(clap_out_events_push),
        };
        let proc_data = ClapProcess {
            steady_time: self.steady_time,
            frames_count: n as u32,
            transport: std::ptr::null(),
            audio_inputs: &in_buf,
            audio_outputs: &mut out_buf,
            audio_inputs_count: 1,
            audio_outputs_count: 1,
            in_events: &in_events,
            out_events: &out_events,
        };

        unsafe {
            if let Some(p_fn) = (*self.plugin).process {
                let _ = p_fn(self.plugin, &proc_data);
            }
        }
        self.pending_events.clear();
        self.steady_time = self.steady_time.wrapping_add(n as i64);

        for i in 0..n {
            let l = self.out_l[i];
            let r = self.out_r[i];
            buf_l[i] = if l.is_finite() { l.clamp(-2.0, 2.0) } else { 0.0 };
            buf_r[i] = if r.is_finite() { r.clamp(-2.0, 2.0) } else { 0.0 };
        }
    }
}

impl Drop for ClapPlugin {
    fn drop(&mut self) {
        unsafe {
            if !self.plugin.is_null() {
                if let Some(f) = (*self.plugin).stop_processing { f(self.plugin); }
                if let Some(f) = (*self.plugin).deactivate { f(self.plugin); }
                if let Some(f) = (*self.plugin).destroy { f(self.plugin); }
            }
            if !self.entry.is_null() {
                if let Some(f) = (*self.entry).deinit { f(); }
            }
        }
    }
}

// ============================================================================
// LADSPA Host (Linux standard audio plugins: LSP, Calf, CAPS, TAP, swh, etc.)
// ============================================================================

#[cfg(target_os = "linux")]
mod ladspa_host {
    use super::*;
    use std::ffi::c_ulong;

    const LADSPA_PORT_INPUT: i32 = 0x1;
    const LADSPA_PORT_OUTPUT: i32 = 0x2;
    const LADSPA_PORT_CONTROL: i32 = 0x4;
    const LADSPA_PORT_AUDIO: i32 = 0x8;
    const LADSPA_HINT_BOUNDED_BELOW: i32 = 0x1;
    const LADSPA_HINT_BOUNDED_ABOVE: i32 = 0x2;
    const LADSPA_HINT_TOGGLED: i32 = 0x4;
    const LADSPA_HINT_SAMPLE_RATE: i32 = 0x8;
    const LADSPA_HINT_LOGARITHMIC: i32 = 0x10;
    const LADSPA_HINT_DEFAULT_MASK: i32 = 0x3C0;
    const LADSPA_HINT_DEFAULT_MINIMUM: i32 = 0x40;
    const LADSPA_HINT_DEFAULT_LOW: i32 = 0x80;
    const LADSPA_HINT_DEFAULT_MIDDLE: i32 = 0xC0;
    const LADSPA_HINT_DEFAULT_HIGH: i32 = 0x100;
    const LADSPA_HINT_DEFAULT_MAXIMUM: i32 = 0x140;
    const LADSPA_HINT_DEFAULT_0: i32 = 0x200;
    const LADSPA_HINT_DEFAULT_1: i32 = 0x240;
    const LADSPA_HINT_DEFAULT_100: i32 = 0x280;
    const LADSPA_HINT_DEFAULT_440: i32 = 0x2C0;

    #[repr(C)]
    struct LadspaPortRangeHint {
        hint_descriptor: i32,
        lower_bound: f32,
        upper_bound: f32,
    }

    #[repr(C)]
    struct LadspaDescriptor {
        unique_id: c_ulong,
        label: *const c_char,
        properties: i32,
        name: *const c_char,
        maker: *const c_char,
        copyright: *const c_char,
        port_count: c_ulong,
        port_descriptors: *const i32,
        port_names: *const *const c_char,
        port_range_hints: *const LadspaPortRangeHint,
        implementation_data: *mut c_void,
        instantiate: Option<unsafe extern "C" fn(*const LadspaDescriptor, c_ulong) -> *mut c_void>,
        connect_port: Option<unsafe extern "C" fn(*mut c_void, c_ulong, *mut f32)>,
        activate: Option<unsafe extern "C" fn(*mut c_void)>,
        run: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
        run_adding: Option<unsafe extern "C" fn(*mut c_void, c_ulong)>,
        set_run_adding_gain: Option<unsafe extern "C" fn(*mut c_void, f32)>,
        deactivate: Option<unsafe extern "C" fn(*mut c_void)>,
        cleanup: Option<unsafe extern "C" fn(*mut c_void)>,
    }

    type LadspaDescriptorFn = unsafe extern "C" fn(c_ulong) -> *const LadspaDescriptor;

    struct ControlSpec {
        min_v: f32,
        max_v: f32,
        log: bool,
        value_box: Box<f32>,
    }

    pub struct LadspaPlugin {
        _lib: Arc<Library>,
        desc: *const LadspaDescriptor,
        handle: *mut c_void,
        name: String,
        path: String,
        params_meta: Vec<VstParamInfo>,
        controls: Vec<ControlSpec>,
        _dummy_ctrl_outs: Vec<Box<f32>>,
        audio_in_ports: Vec<c_ulong>,
        audio_out_ports: Vec<c_ulong>,
        in_l: Vec<f32>,
        in_r: Vec<f32>,
        out_l: Vec<f32>,
        out_r: Vec<f32>,
    }

    unsafe impl Send for LadspaPlugin {}

    impl LadspaPlugin {
        pub fn load(
            path: &Path,
            fallback_name: &str,
            sample_rate: f32,
            max_block: usize,
        ) -> Result<Self, String> {
            let lib = unsafe { Library::new(path) }.map_err(|e| format!("LADSPA LOAD ERR: {}", e))?;
            let desc_fn: Symbol<LadspaDescriptorFn> = unsafe { lib.get(b"ladspa_descriptor\0") }
                .map_err(|_| "NOT A VALID LADSPA PLUGIN".to_string())?;
            let desc = unsafe { desc_fn(0) };
            if desc.is_null() {
                return Err("LADSPA DESCRIPTOR NULL".to_string());
            }

            let block = max_block.clamp(64, 4096);
            let mut in_l = vec![0.0f32; block];
            let mut in_r = vec![0.0f32; block];
            let mut out_l = vec![0.0f32; block];
            let mut out_r = vec![0.0f32; block];

            let (handle, name, params_meta, mut controls, mut dummy_ctrl_outs, audio_in_ports, audio_out_ports) = unsafe {
                let d = &*desc;
                let pname = if !d.name.is_null() {
                    CStr::from_ptr(d.name).to_str().unwrap_or(fallback_name).trim().to_string()
                } else {
                    fallback_name.to_string()
                };
                let handle = d
                    .instantiate
                    .map(|f| f(desc, sample_rate.round().max(8000.0) as c_ulong))
                    .unwrap_or(std::ptr::null_mut());
                if handle.is_null() {
                    return Err("LADSPA INSTANTIATE FAILED".to_string());
                }

                let pcount = d.port_count as usize;
                let mut params_meta = Vec::new();
                let mut controls = Vec::new();
                let mut dummy_ctrl_outs = Vec::new();
                let mut audio_in_ports = Vec::new();
                let mut audio_out_ports = Vec::new();

                for i in 0..pcount {
                    let pd = *d.port_descriptors.add(i);
                    let is_in = (pd & LADSPA_PORT_INPUT) != 0;
                    let is_out = (pd & LADSPA_PORT_OUTPUT) != 0;
                    let is_audio = (pd & LADSPA_PORT_AUDIO) != 0;
                    let is_ctrl = (pd & LADSPA_PORT_CONTROL) != 0;

                    if is_audio && is_in {
                        audio_in_ports.push(i as c_ulong);
                    } else if is_audio && is_out {
                        audio_out_ports.push(i as c_ulong);
                    } else if is_ctrl && is_in {
                        let nm_ptr = *d.port_names.add(i);
                        let nm = if !nm_ptr.is_null() {
                            CStr::from_ptr(nm_ptr).to_str().unwrap_or("").trim().to_string()
                        } else {
                            format!("PARAM {}", controls.len() + 1)
                        };
                        let hint = &*d.port_range_hints.add(i);
                        let hd = hint.hint_descriptor;
                        let sr_mul = if (hd & LADSPA_HINT_SAMPLE_RATE) != 0 { sample_rate } else { 1.0 };
                        let toggled = (hd & LADSPA_HINT_TOGGLED) != 0;
                        let min_v = if toggled {
                            0.0
                        } else if (hd & LADSPA_HINT_BOUNDED_BELOW) != 0 {
                            hint.lower_bound * sr_mul
                        } else {
                            0.0
                        };
                        let mut max_v = if toggled {
                            1.0
                        } else if (hd & LADSPA_HINT_BOUNDED_ABOVE) != 0 {
                            hint.upper_bound * sr_mul
                        } else {
                            min_v + 1.0
                        };
                        if max_v <= min_v {
                            max_v = min_v + 1.0;
                        }
                        let log = (hd & LADSPA_HINT_LOGARITHMIC) != 0 && min_v > 0.0 && max_v > min_v;
                        let def_v = match hd & LADSPA_HINT_DEFAULT_MASK {
                            LADSPA_HINT_DEFAULT_MINIMUM => min_v,
                            LADSPA_HINT_DEFAULT_LOW => if log { min_v.powf(0.75) * max_v.powf(0.25) } else { min_v * 0.75 + max_v * 0.25 },
                            LADSPA_HINT_DEFAULT_MIDDLE => if log { (min_v * max_v).sqrt() } else { 0.5 * (min_v + max_v) },
                            LADSPA_HINT_DEFAULT_HIGH => if log { min_v.powf(0.25) * max_v.powf(0.75) } else { min_v * 0.25 + max_v * 0.75 },
                            LADSPA_HINT_DEFAULT_MAXIMUM => max_v,
                            LADSPA_HINT_DEFAULT_0 => 0.0f32.clamp(min_v, max_v),
                            LADSPA_HINT_DEFAULT_1 => 1.0f32.clamp(min_v, max_v),
                            LADSPA_HINT_DEFAULT_100 => 100.0f32.clamp(min_v, max_v),
                            LADSPA_HINT_DEFAULT_440 => 440.0f32.clamp(min_v, max_v),
                            _ => 0.5 * (min_v + max_v),
                        };
                        let norm = if log {
                            ((def_v.max(min_v) / min_v).ln() / (max_v / min_v).ln()).clamp(0.0, 1.0)
                        } else {
                            ((def_v - min_v) / (max_v - min_v)).clamp(0.0, 1.0)
                        };
                        let mut vbox = Box::new(def_v);
                        if let Some(cp) = d.connect_port {
                            cp(handle, i as c_ulong, &mut *vbox as *mut f32);
                        }
                        params_meta.push(VstParamInfo {
                            id: i as u32,
                            name: nm,
                            unit: String::new(),
                            value: norm,
                            default_value: norm,
                        });
                        controls.push(ControlSpec {
                            min_v,
                            max_v,
                            log,
                            value_box: vbox,
                        });
                    } else if is_ctrl && is_out {
                        let mut vbox = Box::new(0.0f32);
                        if let Some(cp) = d.connect_port {
                            cp(handle, i as c_ulong, &mut *vbox as *mut f32);
                        }
                        dummy_ctrl_outs.push(vbox);
                    }
                }

                if let Some(cp) = d.connect_port {
                    for (idx, &port) in audio_in_ports.iter().enumerate() {
                        let ptr = if idx == 0 { in_l.as_mut_ptr() } else { in_r.as_mut_ptr() };
                        cp(handle, port, ptr);
                    }
                    for (idx, &port) in audio_out_ports.iter().enumerate() {
                        let ptr = if idx == 0 { out_l.as_mut_ptr() } else { out_r.as_mut_ptr() };
                        cp(handle, port, ptr);
                    }
                }
                if let Some(act) = d.activate {
                    act(handle);
                }

                (handle, pname, params_meta, controls, dummy_ctrl_outs, audio_in_ports, audio_out_ports)
            };

            // Re-connect control pointers after moving into Vec (Box addresses are stable on heap!)
            let _ = (&mut controls, &mut dummy_ctrl_outs);
            Ok(Self {
                _lib: Arc::new(lib),
                desc,
                handle,
                name,
                path: path.to_string_lossy().to_string(),
                params_meta,
                controls,
                _dummy_ctrl_outs: dummy_ctrl_outs,
                audio_in_ports,
                audio_out_ports,
                in_l,
                in_r,
                out_l,
                out_r,
            })
        }
    }

    impl VstProcessor for LadspaPlugin {
        fn name(&self) -> &str { &self.name }
        fn format(&self) -> VstFormat { VstFormat::Ladspa }
        fn path(&self) -> &str { &self.path }
        fn params(&self) -> Vec<VstParamInfo> { self.params_meta.clone() }
        fn editor_handle(&self) -> Option<VstEditorHandle> { None }

        fn set_param(&mut self, param_idx: usize, value: f32) {
            let (Some(meta), Some(ctrl)) = (
                self.params_meta.get_mut(param_idx),
                self.controls.get_mut(param_idx),
            ) else {
                return;
            };
            let n = value.clamp(0.0, 1.0);
            meta.value = n;
            *ctrl.value_box = if ctrl.log {
                ctrl.min_v * (ctrl.max_v / ctrl.min_v).powf(n)
            } else {
                ctrl.min_v + n * (ctrl.max_v - ctrl.min_v)
            };
        }

        fn process_stereo(&mut self, buf_l: &mut [f32], buf_r: &mut [f32]) {
            let n = buf_l.len().min(buf_r.len());
            if n == 0 || self.audio_out_ports.is_empty() {
                return;
            }
            if n > self.in_l.len() {
                self.in_l.resize(n, 0.0);
                self.in_r.resize(n, 0.0);
                self.out_l.resize(n, 0.0);
                self.out_r.resize(n, 0.0);
            }
            if self.audio_in_ports.len() == 1 {
                for i in 0..n {
                    self.in_l[i] = 0.5 * (buf_l[i] + buf_r[i]);
                }
            } else {
                self.in_l[..n].copy_from_slice(&buf_l[..n]);
                self.in_r[..n].copy_from_slice(&buf_r[..n]);
            }
            self.out_l[..n].fill(0.0);
            self.out_r[..n].fill(0.0);

            unsafe {
                let d = &*self.desc;
                if let Some(cp) = d.connect_port {
                    for (idx, &port) in self.audio_in_ports.iter().enumerate() {
                        let ptr = if idx == 0 { self.in_l.as_mut_ptr() } else { self.in_r.as_mut_ptr() };
                        cp(self.handle, port, ptr);
                    }
                    for (idx, &port) in self.audio_out_ports.iter().enumerate() {
                        let ptr = if idx == 0 { self.out_l.as_mut_ptr() } else { self.out_r.as_mut_ptr() };
                        cp(self.handle, port, ptr);
                    }
                }
                if let Some(run_fn) = d.run {
                    run_fn(self.handle, n as c_ulong);
                }
            }

            let mono_out = self.audio_out_ports.len() == 1;
            for i in 0..n {
                let l = self.out_l[i];
                let r = if mono_out { l } else { self.out_r[i] };
                buf_l[i] = if l.is_finite() { l.clamp(-2.0, 2.0) } else { 0.0 };
                buf_r[i] = if r.is_finite() { r.clamp(-2.0, 2.0) } else { 0.0 };
            }
        }
    }

    impl Drop for LadspaPlugin {
        fn drop(&mut self) {
            unsafe {
                if !self.desc.is_null() && !self.handle.is_null() {
                    let d = &*self.desc;
                    if let Some(deact) = d.deactivate { deact(self.handle); }
                    if let Some(clean) = d.cleanup { clean(self.handle); }
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
use ladspa_host::LadspaPlugin;

// ============================================================================
// Native OS Floating Editor Window Host (Linux X11/XWayland + Windows Win32 HWND)
// ============================================================================

struct TimerEntry {
    handler: usize,
    interval_ms: u64,
    next_fire: Instant,
}

struct FdEntry {
    handler: usize,
    fd: i32,
}

struct RunLoopState {
    timers: Vec<TimerEntry>,
    fds: Vec<FdEntry>,
    resize_req: Option<(i32, i32)>,
}

#[repr(C)]
struct HostPlugFrame {
    plug_frame_vtbl: *const IPlugFrameVtbl,
    run_loop_vtbl: *const IRunLoopVtbl,
    state: Arc<Mutex<RunLoopState>>,
}

unsafe extern "system" fn pf_qi(
    this: *mut c_void,
    iid_req: *const [u8; 16],
    obj: *mut *mut c_void,
) -> TResult {
    if iid_req.is_null() || obj.is_null() {
        return K_NO_INTERFACE;
    }
    let req = unsafe { *iid_req };
    if req == IID_FUNKNOWN || req == IID_IPLUG_FRAME {
        unsafe { *obj = this };
        K_RESULT_OK
    } else {
        #[cfg(target_os = "linux")]
        if req == IID_IRUN_LOOP {
            // IRunLoop is Linux-only in VST3 SDK; never expose it on Windows!
            let pf = this as *mut HostPlugFrame;
            unsafe { *obj = &mut (*pf).run_loop_vtbl as *mut *const IRunLoopVtbl as *mut c_void };
            return K_RESULT_OK;
        }
        unsafe { *obj = std::ptr::null_mut() };
        K_NO_INTERFACE
    }
}

unsafe extern "system" fn rl_qi(
    this: *mut c_void,
    iid_req: *const [u8; 16],
    obj: *mut *mut c_void,
) -> TResult {
    // Recover HostPlugFrame base from &run_loop_vtbl
    let base = unsafe { (this as *mut u8).sub(std::mem::size_of::<*const IPlugFrameVtbl>()) } as *mut c_void;
    unsafe { pf_qi(base, iid_req, obj) }
}

unsafe extern "system" fn pf_ref(_: *mut c_void) -> u32 { 1 }

unsafe extern "system" fn pf_resize_view(
    this: *mut c_void,
    _view: *mut c_void,
    new_size: *mut ViewRect,
) -> TResult {
    if new_size.is_null() {
        return K_NOT_IMPLEMENTED;
    }
    let pf = unsafe { &*(this as *const HostPlugFrame) };
    let r = unsafe { *new_size };
    let w = (r.right - r.left).clamp(240, 2400);
    let h = (r.bottom - r.top).clamp(160, 1600);
    // Defer actual SetWindowPos + onSize to host poll loop to prevent JUCE attached()->resizeView()->onSize() recursion!
    if let Ok(mut st) = pf.state.lock() {
        st.resize_req = Some((w, h));
    }
    K_RESULT_OK
}

unsafe fn rl_to_frame<'a>(this: *mut c_void) -> &'a HostPlugFrame {
    let base = unsafe { (this as *mut u8).sub(std::mem::size_of::<*const IPlugFrameVtbl>()) } as *const HostPlugFrame;
    unsafe { &*base }
}

unsafe extern "system" fn rl_reg_fd(this: *mut c_void, handler: *mut c_void, fd: i32) -> TResult {
    if handler.is_null() || fd < 0 {
        return -1;
    }
    let pf = unsafe { rl_to_frame(this) };
    if let Ok(mut st) = pf.state.lock() {
        st.fds.retain(|e| e.handler != handler as usize || e.fd != fd);
        st.fds.push(FdEntry { handler: handler as usize, fd });
    }
    K_RESULT_OK
}

unsafe extern "system" fn rl_unreg_fd(this: *mut c_void, handler: *mut c_void) -> TResult {
    let pf = unsafe { rl_to_frame(this) };
    if let Ok(mut st) = pf.state.lock() {
        st.fds.retain(|e| e.handler != handler as usize);
    }
    K_RESULT_OK
}

unsafe extern "system" fn rl_reg_timer(this: *mut c_void, handler: *mut c_void, ms: u64) -> TResult {
    if handler.is_null() {
        return -1;
    }
    let pf = unsafe { rl_to_frame(this) };
    let interval = ms.max(8);
    if let Ok(mut st) = pf.state.lock() {
        st.timers.retain(|t| t.handler != handler as usize);
        st.timers.push(TimerEntry {
            handler: handler as usize,
            interval_ms: interval,
            next_fire: Instant::now() + Duration::from_millis(interval),
        });
    }
    K_RESULT_OK
}

unsafe extern "system" fn rl_unreg_timer(this: *mut c_void, handler: *mut c_void) -> TResult {
    let pf = unsafe { rl_to_frame(this) };
    if let Ok(mut st) = pf.state.lock() {
        st.timers.retain(|t| t.handler != handler as usize);
    }
    K_RESULT_OK
}

static PLUG_FRAME_VTBL: IPlugFrameVtbl = IPlugFrameVtbl {
    base: FUnknownVtbl { query_interface: pf_qi, add_ref: pf_ref, release: pf_ref },
    resize_view: pf_resize_view,
};

static RUN_LOOP_VTBL: IRunLoopVtbl = IRunLoopVtbl {
    base: FUnknownVtbl { query_interface: rl_qi, add_ref: pf_ref, release: pf_ref },
    register_event_handler: rl_reg_fd,
    unregister_event_handler: rl_unreg_fd,
    register_timer: rl_reg_timer,
    unregister_timer: rl_unreg_timer,
};

#[cfg(target_os = "linux")]
#[repr(C)]
struct PollFd {
    fd: i32,
    events: i16,
    revents: i16,
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
}

#[cfg(target_os = "linux")]
static X11_THREADS_INIT: std::sync::Once = std::sync::Once::new();

#[cfg(target_os = "linux")]
fn run_native_editor_window(
    kind: VstFormat,
    raw_handle: usize,
    title: &str,
    open_flag: &Arc<AtomicBool>,
) -> Result<(), String> {
    use std::ffi::{c_long, c_uint, c_ulong, CString};

    let x11 = unsafe { Library::new("libX11.so.6") }
        .or_else(|_| unsafe { Library::new("libX11.so") })
        .map_err(|_| "X11 NOT AVAILABLE".to_string())?;

    type XInitThreadsFn = unsafe extern "C" fn() -> i32;
    X11_THREADS_INIT.call_once(|| {
        if let Ok(init_fn) = unsafe { x11.get::<XInitThreadsFn>(b"XInitThreads\0") } {
            unsafe { let _ = init_fn(); }
        }
    });

    type XOpenDisplayFn = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type XCloseDisplayFn = unsafe extern "C" fn(*mut c_void) -> i32;
    type XDefaultScreenFn = unsafe extern "C" fn(*mut c_void) -> i32;
    type XRootWindowFn = unsafe extern "C" fn(*mut c_void, i32) -> c_ulong;
    type XCreateSimpleWindowFn = unsafe extern "C" fn(
        *mut c_void, c_ulong, i32, i32, c_uint, c_uint, c_uint, c_ulong, c_ulong,
    ) -> c_ulong;
    type XDestroyWindowFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> i32;
    type XMapWindowFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> i32;
    type XResizeWindowFn = unsafe extern "C" fn(*mut c_void, c_ulong, c_uint, c_uint) -> i32;
    type XStoreNameFn = unsafe extern "C" fn(*mut c_void, c_ulong, *const c_char) -> i32;
    type XInternAtomFn = unsafe extern "C" fn(*mut c_void, *const c_char, i32) -> c_ulong;
    type XSetWMProtocolsFn = unsafe extern "C" fn(*mut c_void, c_ulong, *mut c_ulong, i32) -> i32;
    type XSelectInputFn = unsafe extern "C" fn(*mut c_void, c_ulong, c_long) -> i32;
    type XPendingFn = unsafe extern "C" fn(*mut c_void) -> i32;
    type XNextEventFn = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32;
    type XFlushFn = unsafe extern "C" fn(*mut c_void) -> i32;

    let x_open: Symbol<XOpenDisplayFn> = unsafe { x11.get(b"XOpenDisplay\0") }.map_err(|e| e.to_string())?;
    let x_close: Symbol<XCloseDisplayFn> = unsafe { x11.get(b"XCloseDisplay\0") }.map_err(|e| e.to_string())?;
    let x_def_scr: Symbol<XDefaultScreenFn> = unsafe { x11.get(b"XDefaultScreen\0") }.map_err(|e| e.to_string())?;
    let x_root: Symbol<XRootWindowFn> = unsafe { x11.get(b"XRootWindow\0") }.map_err(|e| e.to_string())?;
    let x_create: Symbol<XCreateSimpleWindowFn> = unsafe { x11.get(b"XCreateSimpleWindow\0") }.map_err(|e| e.to_string())?;
    let x_destroy: Symbol<XDestroyWindowFn> = unsafe { x11.get(b"XDestroyWindow\0") }.map_err(|e| e.to_string())?;
    let x_map: Symbol<XMapWindowFn> = unsafe { x11.get(b"XMapWindow\0") }.map_err(|e| e.to_string())?;
    let x_resize: Symbol<XResizeWindowFn> = unsafe { x11.get(b"XResizeWindow\0") }.map_err(|e| e.to_string())?;
    let x_store_name: Symbol<XStoreNameFn> = unsafe { x11.get(b"XStoreName\0") }.map_err(|e| e.to_string())?;
    let x_intern: Symbol<XInternAtomFn> = unsafe { x11.get(b"XInternAtom\0") }.map_err(|e| e.to_string())?;
    let x_wm_proto: Symbol<XSetWMProtocolsFn> = unsafe { x11.get(b"XSetWMProtocols\0") }.map_err(|e| e.to_string())?;
    let x_select: Symbol<XSelectInputFn> = unsafe { x11.get(b"XSelectInput\0") }.map_err(|e| e.to_string())?;
    let x_pending: Symbol<XPendingFn> = unsafe { x11.get(b"XPending\0") }.map_err(|e| e.to_string())?;
    let x_next: Symbol<XNextEventFn> = unsafe { x11.get(b"XNextEvent\0") }.map_err(|e| e.to_string())?;
    let x_flush: Symbol<XFlushFn> = unsafe { x11.get(b"XFlush\0") }.map_err(|e| e.to_string())?;

    let display = unsafe { x_open(std::ptr::null()) };
    if display.is_null() {
        return Err("COULD NOT OPEN X11 DISPLAY".to_string());
    }
    let screen = unsafe { x_def_scr(display) };
    let root = unsafe { x_root(display, screen) };
    let mut win_w = 820u32;
    let mut win_h = 540u32;

    let rl_state = Arc::new(Mutex::new(RunLoopState {
        timers: Vec::new(),
        fds: Vec::new(),
        resize_req: None,
    }));
    let mut plug_frame = Box::new(HostPlugFrame {
        plug_frame_vtbl: &PLUG_FRAME_VTBL,
        run_loop_vtbl: &RUN_LOOP_VTBL,
        state: rl_state.clone(),
    });

    let mut vst3_view: *mut c_void = std::ptr::null_mut();
    let mut clap_gui: *const ClapPluginGui = std::ptr::null();
    let clap_plugin_ptr: *const ClapPluginRaw = if kind == VstFormat::Clap {
        raw_handle as *const ClapPluginRaw
    } else {
        std::ptr::null()
    };

    if kind == VstFormat::Vst3 {
        let controller = raw_handle as *mut c_void;
        unsafe {
            let ec_vtbl = &**(controller as *const *const IEditControllerVtbl);
            let view = (ec_vtbl.create_view)(controller, b"editor\0".as_ptr() as *const c_char);
            if view.is_null() {
                x_close(display);
                return Err("PLUGIN HAS NO CUSTOM UI".to_string());
            }
            let v_vtbl = &**(view as *const *const IPlugViewVtbl);
            let mut r = ViewRect::default();
            if (v_vtbl.get_size)(view, &mut r) == K_RESULT_OK {
                let rw = (r.right - r.left).clamp(240, 2200) as u32;
                let rh = (r.bottom - r.top).clamp(160, 1400) as u32;
                if rw >= 240 && rh >= 160 {
                    win_w = rw;
                    win_h = rh;
                }
            }
            let _ = (v_vtbl.set_frame)(view, &mut *plug_frame as *mut HostPlugFrame as *mut c_void);
            vst3_view = view;
        }
    } else if kind == VstFormat::Clap && !clap_plugin_ptr.is_null() {
        unsafe {
            let gui_ext = (*clap_plugin_ptr)
                .get_extension
                .map(|f| f(clap_plugin_ptr, b"clap.gui\0".as_ptr() as *const c_char))
                .unwrap_or(std::ptr::null()) as *const ClapPluginGui;
            if gui_ext.is_null() {
                x_close(display);
                return Err("CLAP HAS NO CUSTOM UI".to_string());
            }
            let api = b"x11\0".as_ptr() as *const c_char;
            let supported = (*gui_ext)
                .is_api_supported
                .map(|f| f(clap_plugin_ptr, api, false))
                .unwrap_or(false);
            if !supported || !(*gui_ext).create.map(|f| f(clap_plugin_ptr, api, false)).unwrap_or(false) {
                x_close(display);
                return Err("CLAP X11 UI NOT SUPPORTED".to_string());
            }
            let (mut cw, mut ch) = (0u32, 0u32);
            if (*gui_ext).get_size.map(|f| f(clap_plugin_ptr, &mut cw, &mut ch)).unwrap_or(false)
                && cw >= 200
                && ch >= 120
            {
                win_w = cw.clamp(240, 2200);
                win_h = ch.clamp(160, 1400);
            }
            clap_gui = gui_ext;
        }
    }

    let win = unsafe { x_create(display, root, 120, 120, win_w, win_h, 0, 0, 0x16181E) };
    if let Ok(cname) = CString::new(format!("fihhlab · {}", title)) {
        unsafe { x_store_name(display, win, cname.as_ptr()) };
    }
    let mut wm_delete = unsafe { x_intern(display, b"WM_DELETE_WINDOW\0".as_ptr() as *const c_char, 0) };
    unsafe {
        x_wm_proto(display, win, &mut wm_delete, 1);
        x_select(display, win, 0x0002_0000 | 0x0000_8000); // StructureNotifyMask | ExposureMask
        x_map(display, win);
        x_flush(display);
    }

    if kind == VstFormat::Vst3 && !vst3_view.is_null() {
        unsafe {
            let v_vtbl = &**(vst3_view as *const *const IPlugViewVtbl);
            let res = (v_vtbl.attached)(
                vst3_view,
                win as *mut c_void,
                b"X11EmbedWindowID\0".as_ptr() as *const c_char,
            );
            if res != K_RESULT_OK {
                let _ = (v_vtbl.set_frame)(vst3_view, std::ptr::null_mut());
                (v_vtbl.base.release)(vst3_view);
                x_destroy(display, win);
                x_close(display);
                return Err("VST3 UI ATTACH FAILED".to_string());
            }
        }
    } else if kind == VstFormat::Clap && !clap_gui.is_null() {
        unsafe {
            let cw = ClapWindow {
                api: b"x11\0".as_ptr() as *const c_char,
                handle: win as usize,
            };
            let ok = (*clap_gui).set_parent.map(|f| f(clap_plugin_ptr, &cw)).unwrap_or(false);
            if !ok {
                if let Some(d) = (*clap_gui).destroy { d(clap_plugin_ptr); }
                x_destroy(display, win);
                x_close(display);
                return Err("CLAP UI ATTACH FAILED".to_string());
            }
            if let Some(show_fn) = (*clap_gui).show {
                let _ = show_fn(clap_plugin_ptr);
            }
        }
    } else if kind == VstFormat::Vst2 {
        let effect = raw_handle as *mut AEffect;
        unsafe {
            if let Some(disp) = (*effect).dispatcher {
                disp(effect, EFF_EDIT_OPEN, 0, 0, win as *mut c_void, 0.0);
                let mut rect_ptr: *mut Vst2ERect = std::ptr::null_mut();
                disp(
                    effect,
                    EFF_EDIT_GET_RECT,
                    0,
                    0,
                    &mut rect_ptr as *mut *mut Vst2ERect as *mut c_void,
                    0.0,
                );
                if !rect_ptr.is_null() {
                    let r = &*rect_ptr;
                    let rw = (r.right - r.left).clamp(240, 2200) as u32;
                    let rh = (r.bottom - r.top).clamp(160, 1400) as u32;
                    x_resize(display, win, rw, rh);
                    x_flush(display);
                }
            }
        }
    }

    // Event loop: pump X11 events + VST3 IRunLoop FDs & timers (or VST2 effEditIdle)
    #[repr(C)]
    struct XEventBuf {
        kind: i32,
        _pad: [u8; 188],
    }
    let mut ev: XEventBuf = unsafe { std::mem::zeroed() };
    let mut last_idle = Instant::now();

    while open_flag.load(Ordering::Relaxed) {
        unsafe {
            while x_pending(display) > 0 {
                x_next(display, &mut ev as *mut XEventBuf as *mut c_void);
                // ClientMessage == 33 (WM_DELETE_WINDOW)
                if ev.kind == 33 {
                    open_flag.store(false, Ordering::Relaxed);
                }
            }
        }

        // Apply pending plugin resize request
        let pending_resize = rl_state.lock().ok().and_then(|mut st| st.resize_req.take());
        if let Some((rw, rh)) = pending_resize {
            unsafe {
                x_resize(display, win, rw as u32, rh as u32);
                x_flush(display);
            }
        }

        // Poll registered VST3 IRunLoop file descriptors
        let fds_snap: Vec<(usize, i32)> = rl_state
            .lock()
            .map(|st| st.fds.iter().map(|e| (e.handler, e.fd)).collect())
            .unwrap_or_default();
        if !fds_snap.is_empty() {
            let mut pfds: Vec<PollFd> = fds_snap
                .iter()
                .map(|&(_, fd)| PollFd { fd, events: 1, revents: 0 }) // POLLIN = 1
                .collect();
            let ready = unsafe { poll(pfds.as_mut_ptr(), pfds.len(), 0) };
            if ready > 0 {
                for (i, pfd) in pfds.iter().enumerate() {
                    if (pfd.revents & 1) != 0 {
                        let h = fds_snap[i].0 as *mut c_void;
                        unsafe {
                            let h_vtbl = &**(h as *const *const IEventHandlerVtbl);
                            (h_vtbl.on_fd_is_set)(h, pfd.fd);
                        }
                    }
                }
            }
        }

        // Fire due VST3 IRunLoop timers
        let now = Instant::now();
        let mut due_handlers: Vec<usize> = Vec::new();
        if let Ok(mut st) = rl_state.lock() {
            for t in &mut st.timers {
                if now >= t.next_fire {
                    due_handlers.push(t.handler);
                    t.next_fire = now + Duration::from_millis(t.interval_ms);
                }
            }
        }
        for h_raw in due_handlers {
            let h = h_raw as *mut c_void;
            unsafe {
                let t_vtbl = &**(h as *const *const ITimerHandlerVtbl);
                (t_vtbl.on_timer)(h);
            }
        }

        if kind == VstFormat::Vst2 && last_idle.elapsed() >= Duration::from_millis(30) {
            last_idle = now;
            let effect = raw_handle as *mut AEffect;
            unsafe {
                if let Some(disp) = (*effect).dispatcher {
                    disp(effect, EFF_EDIT_IDLE, 0, 0, std::ptr::null_mut(), 0.0);
                }
            }
        }

        std::thread::sleep(Duration::from_millis(10));
    }

    // Clean detach & destroy
    if kind == VstFormat::Vst3 && !vst3_view.is_null() {
        unsafe {
            let v_vtbl = &**(vst3_view as *const *const IPlugViewVtbl);
            let _ = (v_vtbl.removed)(vst3_view);
            let _ = (v_vtbl.set_frame)(vst3_view, std::ptr::null_mut());
            (v_vtbl.base.release)(vst3_view);
        }
    } else if kind == VstFormat::Clap && !clap_gui.is_null() {
        unsafe {
            if let Some(h) = (*clap_gui).hide { let _ = h(clap_plugin_ptr); }
            if let Some(d) = (*clap_gui).destroy { d(clap_plugin_ptr); }
        }
    } else if kind == VstFormat::Vst2 {
        let effect = raw_handle as *mut AEffect;
        unsafe {
            if let Some(disp) = (*effect).dispatcher {
                disp(effect, EFF_EDIT_CLOSE, 0, 0, std::ptr::null_mut(), 0.0);
            }
        }
    }
    unsafe {
        x_destroy(display, win);
        x_flush(display);
        x_close(display);
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn poll_native_editors() {}

#[cfg(not(target_os = "windows"))]
pub fn has_open_native_editors() -> bool {
    false
}

#[cfg(target_os = "windows")]
mod win32_gui {
    use super::*;
    use std::cell::RefCell;

    const CS_VREDRAW: u32 = 0x0001;
    const CS_HREDRAW: u32 = 0x0002;
    const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
    const WS_CLIPCHILDREN: u32 = 0x0200_0000;
    const WS_CLIPSIBLINGS: u32 = 0x0400_0000;
    const SW_SHOW: i32 = 5;
    const SW_HIDE: i32 = 0;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const WM_CLOSE: u32 = 0x0010;
    const GWLP_USERDATA: i32 = -21;

    #[repr(C)]
    struct WinRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[repr(C)]
    struct WndClassExW {
        cb_size: u32,
        style: u32,
        lpfn_wnd_proc: unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
        h_icon_sm: *mut c_void,
    }

    type OleInitFn = unsafe extern "system" fn(*mut c_void) -> i32;
    type GetModuleHandleWFn = unsafe extern "system" fn(*const u16) -> *mut c_void;
    type LoadCursorWFn = unsafe extern "system" fn(*mut c_void, *const u16) -> *mut c_void;
    type RegisterClassExWFn = unsafe extern "system" fn(*const WndClassExW) -> u16;
    type DefWindowProcWFn = unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize;
    type CreateWindowExWFn = unsafe extern "system" fn(
        u32, *const u16, *const u16, u32, i32, i32, i32, i32,
        *mut c_void, *mut c_void, *mut c_void, *mut c_void,
    ) -> *mut c_void;
    type AdjustWindowRectExFn = unsafe extern "system" fn(*mut WinRect, u32, i32, u32) -> i32;
    type DestroyWindowFn = unsafe extern "system" fn(*mut c_void) -> i32;
    type ShowWindowFn = unsafe extern "system" fn(*mut c_void, i32) -> i32;
    type UpdateWindowFn = unsafe extern "system" fn(*mut c_void) -> i32;
    type SetWindowPosFn = unsafe extern "system" fn(*mut c_void, *mut c_void, i32, i32, i32, i32, u32) -> i32;
    type IsWindowFn = unsafe extern "system" fn(*mut c_void) -> i32;
    type SetWindowLongPtrWFn = unsafe extern "system" fn(*mut c_void, i32, isize) -> isize;
    type GetWindowLongPtrWFn = unsafe extern "system" fn(*mut c_void, i32) -> isize;
    type WglGetCurrentDcFn = unsafe extern "system" fn() -> *mut c_void;
    type WglGetCurrentContextFn = unsafe extern "system" fn() -> *mut c_void;
    type WglMakeCurrentFn = unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32;

    struct WglApi {
        _opengl32: Library,
        get_dc: WglGetCurrentDcFn,
        get_ctx: WglGetCurrentContextFn,
        make_current: WglMakeCurrentFn,
    }

    pub struct WglContextGuard {
        dc: *mut c_void,
        glrc: *mut c_void,
        get_dc: Option<WglGetCurrentDcFn>,
        get_ctx: Option<WglGetCurrentContextFn>,
        make_current: Option<WglMakeCurrentFn>,
    }

    impl WglContextGuard {
        pub fn save() -> Self {
            Self::save_inner(false)
        }

        pub fn save_and_detach() -> Self {
            Self::save_inner(true)
        }

        fn save_inner(detach: bool) -> Self {
            WGL_API.with(|cell| {
                let mut slot = cell.borrow_mut();
                if slot.is_none() {
                    if let Ok(gl) = unsafe { Library::new("opengl32.dll") } {
                        if let (Ok(gdc), Ok(gctx), Ok(mc)) = unsafe {
                            (
                                gl.get::<WglGetCurrentDcFn>(b"wglGetCurrentDC\0"),
                                gl.get::<WglGetCurrentContextFn>(b"wglGetCurrentContext\0"),
                                gl.get::<WglMakeCurrentFn>(b"wglMakeCurrent\0"),
                            )
                        } {
                            let (get_dc, get_ctx, make_current) = (*gdc, *gctx, *mc);
                            *slot = Some(WglApi {
                                _opengl32: gl,
                                get_dc,
                                get_ctx,
                                make_current,
                            });
                        }
                    }
                }
                if let Some(ref api) = *slot {
                    let dc = unsafe { (api.get_dc)() };
                    let glrc = unsafe { (api.get_ctx)() };
                    if detach && !glrc.is_null() {
                        unsafe {
                            let _ = (api.make_current)(std::ptr::null_mut(), std::ptr::null_mut());
                        }
                    }
                    WglContextGuard {
                        dc,
                        glrc,
                        get_dc: Some(api.get_dc),
                        get_ctx: Some(api.get_ctx),
                        make_current: Some(api.make_current),
                    }
                } else {
                    WglContextGuard {
                        dc: std::ptr::null_mut(),
                        glrc: std::ptr::null_mut(),
                        get_dc: None,
                        get_ctx: None,
                        make_current: None,
                    }
                }
            })
        }
    }

    impl Drop for WglContextGuard {
        fn drop(&mut self) {
            if !self.glrc.is_null() {
                if let (Some(gdc), Some(gctx), Some(mc)) = (self.get_dc, self.get_ctx, self.make_current) {
                    unsafe {
                        if gctx() != self.glrc || gdc() != self.dc {
                            let _ = mc(self.dc, self.glrc);
                        }
                    }
                }
            }
        }
    }

    struct Win32Api {
        _user32: Library,
        _kernel32: Library,
        create_win: CreateWindowExWFn,
        adjust_rect: AdjustWindowRectExFn,
        destroy_win: DestroyWindowFn,
        show_win: ShowWindowFn,
        update_win: UpdateWindowFn,
        set_pos: SetWindowPosFn,
        is_win: IsWindowFn,
        set_long_ptr: SetWindowLongPtrWFn,
        get_long_ptr: GetWindowLongPtrWFn,
        def_wnd_proc: DefWindowProcWFn,
        h_instance: *mut c_void,
        class_name: Vec<u16>,
    }

    static mut DEF_WND_PROC_PTR: Option<DefWindowProcWFn> = None;
    static mut SET_LONG_PTR_FN: Option<SetWindowLongPtrWFn> = None;
    static mut SHOW_WIN_FN: Option<ShowWindowFn> = None;

    unsafe extern "system" fn vst_host_wnd_proc(
        hwnd: *mut c_void,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        unsafe {
            if msg == WM_CLOSE {
                // Defer DestroyWindow until poll_native_editors() cleanly detaches IPlugView while HWND is still valid!
                if let Some(set_lp) = SET_LONG_PTR_FN {
                    set_lp(hwnd, GWLP_USERDATA, 1);
                }
                if let Some(show) = SHOW_WIN_FN {
                    show(hwnd, SW_HIDE);
                }
                return 0;
            }
            if let Some(def_proc) = DEF_WND_PROC_PTR {
                def_proc(hwnd, msg, wparam, lparam)
            } else {
                0
            }
        }
    }

    struct ActiveWin32Editor {
        kind: VstFormat,
        raw_handle: usize,
        open_flag: Arc<AtomicBool>,
        _lib: Arc<Library>,
        hwnd: *mut c_void,
        _plug_frame: Box<HostPlugFrame>,
        rl_state: Arc<Mutex<RunLoopState>>,
        vst3_view: *mut c_void,
        clap_gui: *const ClapPluginGui,
        clap_plugin_ptr: *const ClapPluginRaw,
        last_client_size: (i32, i32),
        last_idle: Instant,
    }

    thread_local! {
        static OLE_INIT: RefCell<bool> = const { RefCell::new(false) };
        static WGL_API: RefCell<Option<WglApi>> = const { RefCell::new(None) };
        static WIN32_API: RefCell<Option<Win32Api>> = const { RefCell::new(None) };
        static ACTIVE_EDITORS: RefCell<Vec<ActiveWin32Editor>> = const { RefCell::new(Vec::new()) };
    }

    pub fn ensure_ole() {
        OLE_INIT.with(|cell| {
            if !*cell.borrow() {
                *cell.borrow_mut() = true;
                unsafe {
                    if let Ok(ole32) = Library::new("ole32.dll") {
                        if let Ok(ole_init) = ole32.get::<OleInitFn>(b"OleInitialize\0") {
                            let _ = ole_init(std::ptr::null_mut());
                        }
                        std::mem::forget(ole32);
                    }
                }
            }
        });
    }

    fn with_api<R>(f: impl FnOnce(&Win32Api) -> Result<R, String>) -> Result<R, String> {
        WIN32_API.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                let user32 = unsafe { Library::new("user32.dll") }.map_err(|_| "USER32 LOAD FAILED".to_string())?;
                let kernel32 = unsafe { Library::new("kernel32.dll") }.map_err(|_| "KERNEL32 LOAD FAILED".to_string())?;
                let (
                    create_win,
                    adjust_rect,
                    destroy_win,
                    show_win,
                    update_win,
                    set_pos,
                    is_win,
                    set_long_ptr,
                    get_long_ptr,
                    def_wnd_proc,
                    reg_class,
                    load_cursor,
                    get_mod,
                ) = unsafe {
                    (
                        *user32.get::<CreateWindowExWFn>(b"CreateWindowExW\0").map_err(|e| e.to_string())?,
                        *user32.get::<AdjustWindowRectExFn>(b"AdjustWindowRectEx\0").map_err(|e| e.to_string())?,
                        *user32.get::<DestroyWindowFn>(b"DestroyWindow\0").map_err(|e| e.to_string())?,
                        *user32.get::<ShowWindowFn>(b"ShowWindow\0").map_err(|e| e.to_string())?,
                        *user32.get::<UpdateWindowFn>(b"UpdateWindow\0").map_err(|e| e.to_string())?,
                        *user32.get::<SetWindowPosFn>(b"SetWindowPos\0").map_err(|e| e.to_string())?,
                        *user32.get::<IsWindowFn>(b"IsWindow\0").map_err(|e| e.to_string())?,
                        *user32.get::<SetWindowLongPtrWFn>(b"SetWindowLongPtrW\0").map_err(|e| e.to_string())?,
                        *user32.get::<GetWindowLongPtrWFn>(b"GetWindowLongPtrW\0").map_err(|e| e.to_string())?,
                        *user32.get::<DefWindowProcWFn>(b"DefWindowProcW\0").map_err(|e| e.to_string())?,
                        *user32.get::<RegisterClassExWFn>(b"RegisterClassExW\0").map_err(|e| e.to_string())?,
                        *user32.get::<LoadCursorWFn>(b"LoadCursorW\0").map_err(|e| e.to_string())?,
                        *kernel32.get::<GetModuleHandleWFn>(b"GetModuleHandleW\0").map_err(|e| e.to_string())?,
                    )
                };
                unsafe {
                    DEF_WND_PROC_PTR = Some(def_wnd_proc);
                    SET_LONG_PTR_FN = Some(set_long_ptr);
                    SHOW_WIN_FN = Some(show_win);
                }
                let h_instance = unsafe { get_mod(std::ptr::null()) };
                let class_name: Vec<u16> = "FihhlabVstHostWnd\0".encode_utf16().collect();
                let wc = WndClassExW {
                    cb_size: std::mem::size_of::<WndClassExW>() as u32,
                    style: CS_HREDRAW | CS_VREDRAW,
                    lpfn_wnd_proc: vst_host_wnd_proc,
                    cb_cls_extra: 0,
                    cb_wnd_extra: 0,
                    h_instance,
                    h_icon: std::ptr::null_mut(),
                    h_cursor: unsafe { load_cursor(std::ptr::null_mut(), 32512usize as *const u16) }, // IDC_ARROW
                    hbr_background: 5usize as *mut c_void, // COLOR_WINDOW + 1
                    lpsz_menu_name: std::ptr::null(),
                    lpsz_class_name: class_name.as_ptr(),
                    h_icon_sm: std::ptr::null_mut(),
                };
                let _ = unsafe { reg_class(&wc) };
                *slot = Some(Win32Api {
                    _user32: user32,
                    _kernel32: kernel32,
                    create_win,
                    adjust_rect,
                    destroy_win,
                    show_win,
                    update_win,
                    set_pos,
                    is_win,
                    set_long_ptr,
                    get_long_ptr,
                    def_wnd_proc,
                    h_instance,
                    class_name,
                });
            }
            f(slot.as_ref().unwrap())
        })
    }

    fn outer_size_for_client(api: &Win32Api, cw: i32, ch: i32, style: u32) -> (i32, i32) {
        let mut r = WinRect { left: 0, top: 0, right: cw.clamp(240, 2200), bottom: ch.clamp(160, 1400) };
        unsafe { (api.adjust_rect)(&mut r, style, 0, 0) };
        ((r.right - r.left).max(240), (r.bottom - r.top).max(160))
    }

    pub fn set_dll_dir(dir: Option<&Path>) {
        type SetDllDirectoryWFn = unsafe extern "system" fn(*const u16) -> i32;
        if let Ok(k32) = unsafe { Library::new("kernel32.dll") } {
            if let Ok(set_dir) = unsafe { k32.get::<SetDllDirectoryWFn>(b"SetDllDirectoryW\0") } {
                if let Some(d) = dir {
                    let w: Vec<u16> = d.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
                    unsafe { let _ = set_dir(w.as_ptr()); }
                } else {
                    unsafe { let _ = set_dir(std::ptr::null()); }
                }
            }
        }
    }

    pub fn open_editor(
        kind: VstFormat,
        raw_handle: usize,
        title: &str,
        open_flag: Arc<AtomicBool>,
        lib: Arc<Library>,
    ) -> Result<(), String> {
        ensure_ole();
        let _wgl_guard = WglContextGuard::save_and_detach();
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;

        let mut win_w = 820i32;
        let mut win_h = 540i32;
        let rl_state = Arc::new(Mutex::new(RunLoopState {
            timers: Vec::new(),
            fds: Vec::new(),
            resize_req: None,
        }));
        let mut plug_frame = Box::new(HostPlugFrame {
            plug_frame_vtbl: &PLUG_FRAME_VTBL,
            run_loop_vtbl: &RUN_LOOP_VTBL,
            state: rl_state.clone(),
        });

        let mut vst3_view: *mut c_void = std::ptr::null_mut();
        let mut clap_gui: *const ClapPluginGui = std::ptr::null();
        let clap_plugin_ptr: *const ClapPluginRaw = if kind == VstFormat::Clap {
            raw_handle as *const ClapPluginRaw
        } else {
            std::ptr::null()
        };

        if kind == VstFormat::Vst3 {
            let controller = raw_handle as *mut c_void;
            unsafe {
                let ec_vtbl = &**(controller as *const *const IEditControllerVtbl);
                let view = (ec_vtbl.create_view)(controller, b"editor\0".as_ptr() as *const c_char);
                if view.is_null() {
                    return Err("PLUGIN HAS NO CUSTOM UI".to_string());
                }
                let v_vtbl = &**(view as *const *const IPlugViewVtbl);
                if (v_vtbl.is_platform_type_supported)(view, b"HWND\0".as_ptr() as *const c_char) != K_RESULT_OK {
                    (v_vtbl.base.release)(view);
                    return Err("VST3 HWND NOT SUPPORTED".to_string());
                }
                let _ = (v_vtbl.set_frame)(view, &mut *plug_frame as *mut HostPlugFrame as *mut c_void);
                let mut r = ViewRect::default();
                if (v_vtbl.get_size)(view, &mut r) == K_RESULT_OK {
                    let rw = r.right - r.left;
                    let rh = r.bottom - r.top;
                    if rw >= 160 && rh >= 100 {
                        win_w = rw.clamp(240, 2200);
                        win_h = rh.clamp(160, 1400);
                    }
                }
                vst3_view = view;
            }
        } else if kind == VstFormat::Clap && !clap_plugin_ptr.is_null() {
            unsafe {
                let gui_ext = (*clap_plugin_ptr)
                    .get_extension
                    .map(|f| f(clap_plugin_ptr, b"clap.gui\0".as_ptr() as *const c_char))
                    .unwrap_or(std::ptr::null()) as *const ClapPluginGui;
                if gui_ext.is_null() {
                    return Err("CLAP HAS NO CUSTOM UI".to_string());
                }
                let api_str = b"win32\0".as_ptr() as *const c_char;
                let supported = (*gui_ext).is_api_supported.map(|f| f(clap_plugin_ptr, api_str, false)).unwrap_or(false);
                if !supported || !(*gui_ext).create.map(|f| f(clap_plugin_ptr, api_str, false)).unwrap_or(false) {
                    return Err("CLAP WIN32 UI NOT SUPPORTED".to_string());
                }
                let (mut cw, mut ch) = (0u32, 0u32);
                if (*gui_ext).get_size.map(|f| f(clap_plugin_ptr, &mut cw, &mut ch)).unwrap_or(false)
                    && cw >= 200
                    && ch >= 120
                {
                    win_w = (cw as i32).clamp(240, 2200);
                    win_h = (ch as i32).clamp(160, 1400);
                }
                clap_gui = gui_ext;
            }
        }

        let hwnd = with_api(|api| {
            let (ow, oh) = outer_size_for_client(api, win_w, win_h, style);
            let wtitle: Vec<u16> = format!("fihhlab · {}\0", title).encode_utf16().collect();
            let h = unsafe {
                (api.create_win)(
                    0,
                    api.class_name.as_ptr(),
                    wtitle.as_ptr(),
                    style,
                    120,
                    120,
                    ow,
                    oh,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    api.h_instance,
                    std::ptr::null_mut(),
                )
            };
            if h.is_null() {
                return Err("WIN32 WINDOW FAILED".to_string());
            }
            unsafe {
                (api.set_long_ptr)(h, GWLP_USERDATA, 0);
                (api.show_win)(h, SW_SHOW);
            }
            Ok(h)
        })?;

        if kind == VstFormat::Vst3 && !vst3_view.is_null() {
            unsafe {
                let v_vtbl = &**(vst3_view as *const *const IPlugViewVtbl);
                if (v_vtbl.attached)(vst3_view, hwnd, b"HWND\0".as_ptr() as *const c_char) != K_RESULT_OK {
                    let _ = (v_vtbl.set_frame)(vst3_view, std::ptr::null_mut());
                    (v_vtbl.base.release)(vst3_view);
                    let _ = with_api(|api| { (api.destroy_win)(hwnd); Ok(()) });
                    return Err("VST3 HWND ATTACH FAILED".to_string());
                }
                // Re-query size after attach (some JUCE plugins only report exact size after attached)
                let mut r = ViewRect::default();
                if (v_vtbl.get_size)(vst3_view, &mut r) == K_RESULT_OK {
                    let rw = (r.right - r.left).clamp(240, 2200);
                    let rh = (r.bottom - r.top).clamp(160, 1400);
                    if (r.right - r.left) >= 160 && (r.bottom - r.top) >= 100 && (rw != win_w || rh != win_h) {
                        win_w = rw;
                        win_h = rh;
                        let _ = with_api(|api| {
                            let (ow, oh) = outer_size_for_client(api, rw, rh, style);
                            (api.set_pos)(hwnd, std::ptr::null_mut(), 0, 0, ow, oh, SWP_NOMOVE | SWP_NOZORDER);
                            Ok(())
                        });
                    }
                }
            }
        } else if kind == VstFormat::Clap && !clap_gui.is_null() {
            unsafe {
                let cw = ClapWindow {
                    api: b"win32\0".as_ptr() as *const c_char,
                    handle: hwnd as usize,
                };
                let ok = (*clap_gui).set_parent.map(|f| f(clap_plugin_ptr, &cw)).unwrap_or(false);
                if !ok {
                    if let Some(d) = (*clap_gui).destroy { d(clap_plugin_ptr); }
                    let _ = with_api(|api| { (api.destroy_win)(hwnd); Ok(()) });
                    return Err("CLAP HWND ATTACH FAILED".to_string());
                }
                if let Some(show_fn) = (*clap_gui).show {
                    let _ = show_fn(clap_plugin_ptr);
                }
            }
        } else if kind == VstFormat::Vst2 {
            let effect = raw_handle as *mut AEffect;
            unsafe {
                if let Some(disp) = (*effect).dispatcher {
                    disp(effect, EFF_EDIT_OPEN, 0, 0, hwnd, 0.0);
                    let mut rect_ptr: *mut Vst2ERect = std::ptr::null_mut();
                    disp(
                        effect,
                        EFF_EDIT_GET_RECT,
                        0,
                        0,
                        &mut rect_ptr as *mut *mut Vst2ERect as *mut c_void,
                        0.0,
                    );
                    if !rect_ptr.is_null() {
                        let r = &*rect_ptr;
                        let rw = (r.right - r.left) as i32;
                        let rh = (r.bottom - r.top) as i32;
                        win_w = rw.clamp(240, 2200);
                        win_h = rh.clamp(160, 1400);
                        let _ = with_api(|api| {
                            let (ow, oh) = outer_size_for_client(api, rw, rh, style);
                            (api.set_pos)(hwnd, std::ptr::null_mut(), 0, 0, ow, oh, SWP_NOMOVE | SWP_NOZORDER);
                            Ok(())
                        });
                    }
                }
            }
        }

        let _ = with_api(|api| {
            unsafe {
                (api.show_win)(hwnd, SW_SHOW);
                (api.update_win)(hwnd);
            }
            Ok(())
        });

        ACTIVE_EDITORS.with(|list| {
            list.borrow_mut().push(ActiveWin32Editor {
                kind,
                raw_handle,
                open_flag,
                _lib: lib,
                hwnd,
                _plug_frame: plug_frame,
                rl_state,
                vst3_view,
                clap_gui,
                clap_plugin_ptr,
                last_client_size: (win_w, win_h),
                last_idle: Instant::now(),
            });
        });
        Ok(())
    }

    pub fn poll_all() {
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
        ACTIVE_EDITORS.with(|list| {
            let Ok(mut editors) = list.try_borrow_mut() else {
                return;
            };
            if editors.is_empty() {
                return;
            }
            let _wgl_guard = WglContextGuard::save();
            let mut i = 0;
            while i < editors.len() {
                let mut should_close = !editors[i].open_flag.load(Ordering::Relaxed);
                let hwnd = editors[i].hwnd;
                let _ = with_api(|api| {
                    unsafe {
                        if (api.is_win)(hwnd) == 0 || (api.get_long_ptr)(hwnd, GWLP_USERDATA) != 0 {
                            should_close = true;
                        }
                    }
                    Ok(())
                });

                if should_close {
                    let ed = editors.remove(i);
                    ed.open_flag.store(false, Ordering::SeqCst);
                    if ed.kind == VstFormat::Vst3 && !ed.vst3_view.is_null() {
                        unsafe {
                            let v_vtbl = &**(ed.vst3_view as *const *const IPlugViewVtbl);
                            let _ = (v_vtbl.removed)(ed.vst3_view);
                            let _ = (v_vtbl.set_frame)(ed.vst3_view, std::ptr::null_mut());
                            (v_vtbl.base.release)(ed.vst3_view);
                        }
                    } else if ed.kind == VstFormat::Clap && !ed.clap_gui.is_null() {
                        unsafe {
                            if let Some(h) = (*ed.clap_gui).hide { let _ = h(ed.clap_plugin_ptr); }
                            if let Some(d) = (*ed.clap_gui).destroy { d(ed.clap_plugin_ptr); }
                        }
                    } else if ed.kind == VstFormat::Vst2 {
                        let effect = ed.raw_handle as *mut AEffect;
                        unsafe {
                            if let Some(disp) = (*effect).dispatcher {
                                disp(effect, EFF_EDIT_CLOSE, 0, 0, std::ptr::null_mut(), 0.0);
                            }
                        }
                    }
                    let _ = with_api(|api| {
                        unsafe {
                            if (api.is_win)(ed.hwnd) != 0 {
                                (api.destroy_win)(ed.hwnd);
                            }
                        }
                        Ok(())
                    });
                    continue;
                }

                // Take resize_req and DROP the mutex guard BEFORE calling SetWindowPos / on_size!
                // Otherwise a re-entrant IPlugFrame::resizeView() from JUCE on the same thread deadlocks.
                let pending_resize = editors[i].rl_state.lock().ok().and_then(|mut st| st.resize_req.take());
                if let Some((rw, rh)) = pending_resize {
                    if (rw, rh) != editors[i].last_client_size {
                        editors[i].last_client_size = (rw, rh);
                        let _ = with_api(|api| {
                            let (ow, oh) = outer_size_for_client(api, rw, rh, style);
                            unsafe {
                                (api.set_pos)(hwnd, std::ptr::null_mut(), 0, 0, ow, oh, SWP_NOMOVE | SWP_NOZORDER);
                            }
                            Ok(())
                        });
                        if editors[i].kind == VstFormat::Vst3 && !editors[i].vst3_view.is_null() {
                            let mut vr = ViewRect { left: 0, top: 0, right: rw, bottom: rh };
                            unsafe {
                                let v_vtbl = &**(editors[i].vst3_view as *const *const IPlugViewVtbl);
                                let _ = (v_vtbl.on_size)(editors[i].vst3_view, &mut vr);
                            }
                        }
                    }
                }
                if editors[i].kind == VstFormat::Vst2 && editors[i].last_idle.elapsed() >= Duration::from_millis(30) {
                    editors[i].last_idle = Instant::now();
                    let effect = editors[i].raw_handle as *mut AEffect;
                    unsafe {
                        if let Some(disp) = (*effect).dispatcher {
                            disp(effect, EFF_EDIT_IDLE, 0, 0, std::ptr::null_mut(), 0.0);
                        }
                    }
                }
                i += 1;
            }
        });
    }

    pub fn has_open() -> bool {
        ACTIVE_EDITORS.with(|list| list.try_borrow().map(|b| !b.is_empty()).unwrap_or(true))
    }
}

#[cfg(target_os = "windows")]
fn ensure_win32_ole_initialized() {
    win32_gui::ensure_ole();
}

#[cfg(target_os = "windows")]
fn open_win32_editor_on_main_thread(
    kind: VstFormat,
    raw_handle: usize,
    title: &str,
    open_flag: Arc<AtomicBool>,
    lib: Arc<Library>,
) -> Result<(), String> {
    win32_gui::open_editor(kind, raw_handle, title, open_flag, lib)
}

#[cfg(target_os = "windows")]
pub fn poll_native_editors() {
    win32_gui::poll_all();
}

#[cfg(target_os = "windows")]
pub fn has_open_native_editors() -> bool {
    win32_gui::has_open()
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn run_native_editor_window(
    _kind: VstFormat,
    _raw_handle: usize,
    _title: &str,
    _open_flag: &Arc<AtomicBool>,
) -> Result<(), String> {
    Err("NATIVE PLUGIN UI NOT SUPPORTED ON THIS OS".to_string())
}
