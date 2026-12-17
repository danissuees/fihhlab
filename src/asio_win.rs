//! Pure-Rust native Windows ASIO 2.x COM host (zero C++ / zero Steinberg SDK / zero bindgen).
//! Cross-compiles cleanly from Linux (x86_64-pc-windows-gnu) and runs natively with
//! ASIO4ALL, Focusrite USB ASIO, Behringer UMC ASIO, FL Studio ASIO, FlexASIO, etc.

#![cfg(target_os = "windows")]

use crate::engine::FihhlabEngine;
use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};

const HKEY_LOCAL_MACHINE: isize = 0x8000_0002u32 as isize;
const KEY_READ: u32 = 0x0002_0019;
const COINIT_APARTMENTTHREADED: u32 = 0x2;
const CLSCTX_INPROC_SERVER: u32 = 0x1;
const THREAD_PRIORITY_TIME_CRITICAL: i32 = 15;

// ASIO sample types (LSB = little-endian x86_64)
const ASIO_ST_INT16_LSB: i32 = 16;
const ASIO_ST_INT24_LSB: i32 = 17;
const ASIO_ST_INT32_LSB: i32 = 18;
const ASIO_ST_FLOAT32_LSB: i32 = 19;
const ASIO_ST_FLOAT64_LSB: i32 = 20;
const ASIO_ST_INT32_LSB16: i32 = 21; // 16-bit audio in low bits of 32-bit int
const ASIO_ST_INT32_LSB18: i32 = 22; // 18-bit audio in low bits of 32-bit int
const ASIO_ST_INT32_LSB20: i32 = 23; // 20-bit audio in low bits of 32-bit int
const ASIO_ST_INT32_LSB24: i32 = 24; // 24-bit audio in low bits of 32-bit int (common in ASIO4ALL/Focusrite!)

// ASIO message selectors
const K_ASIO_SELECTOR_SUPPORTED: i32 = 1;
const K_ASIO_ENGINE_VERSION: i32 = 2;
const K_ASIO_RESET_REQUEST: i32 = 3;
const K_ASIO_BUFFER_SIZE_CHANGE: i32 = 4;
const K_ASIO_RESYNC_REQUEST: i32 = 5;
const K_ASIO_LATENCIES_CHANGED: i32 = 6;
const K_ASIO_SUPPORTS_TIME_INFO: i32 = 7;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        hkey: isize,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut isize,
    ) -> i32;
    fn RegEnumKeyExW(
        hkey: isize,
        dw_index: u32,
        lp_name: *mut u16,
        lpcch_name: *mut u32,
        lp_reserved: *mut u32,
        lp_class: *mut u16,
        lpcch_class: *mut u32,
        lpft_last_write_time: *mut c_void,
    ) -> i32;
    fn RegQueryValueExW(
        hkey: isize,
        lp_value_name: *const u16,
        lp_reserved: *mut u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> i32;
    fn RegCloseKey(hkey: isize) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
    fn CoUninitialize();
    fn CLSIDFromString(lpsz: *const u16, pclsid: *mut Guid) -> i32;
    fn CoCreateInstance(
        rclsid: *const Guid,
        p_unk_outer: *mut c_void,
        dw_cls_context: u32,
        riid: *const Guid,
        ppv: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetDesktopWindow() -> *mut c_void;
    fn PeekMessageW(
        lp_msg: *mut c_void,
        hwnd: *mut c_void,
        w_msg_filter_min: u32,
        w_msg_filter_max: u32,
        w_remove_msg: u32,
    ) -> i32;
    fn TranslateMessage(lp_msg: *const c_void) -> i32;
    fn DispatchMessageW(lp_msg: *const c_void) -> isize;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> isize;
    fn SetThreadPriority(h_thread: isize, n_priority: i32) -> i32;
}

#[link(name = "avrt")]
unsafe extern "system" {
    fn AvSetMmThreadCharacteristicsW(task_name: *const u16, task_index: *mut u32) -> isize;
    fn AvRevertMmThreadCharacteristics(avrt_handle: isize) -> i32;
}

struct AsioMmcssGuard(isize);
impl Drop for AsioMmcssGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                let _ = AvRevertMmThreadCharacteristics(self.0);
            }
        }
    }
}

#[inline]
fn boost_asio_callback_thread_once() {
    std::thread_local! {
        static BOOSTED: std::cell::RefCell<Option<AsioMmcssGuard>> = const { std::cell::RefCell::new(None) };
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
        *slot = Some(AsioMmcssGuard(handle));
    });
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct AsioBufferInfo {
    is_input: i32,
    channel_num: i32,
    buffers: [*mut c_void; 2],
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
struct AsioChannelInfo {
    channel: i32,
    is_input: i32,
    is_active: i32,
    channel_group: i32,
    sample_type: i32,
    name: [u8; 32],
}

#[repr(C)]
struct AsioCallbacks {
    buffer_switch: unsafe extern "C" fn(i32, i32),
    sample_rate_did_change: unsafe extern "C" fn(f64),
    asio_message: unsafe extern "C" fn(i32, i32, *mut c_void, *mut f64) -> i32,
    buffer_switch_time_info: unsafe extern "C" fn(*mut c_void, i32, i32) -> *mut c_void,
}

#[repr(C)]
struct IAsioVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    init: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32,
    get_driver_name: unsafe extern "system" fn(*mut c_void, *mut c_char),
    get_driver_version: unsafe extern "system" fn(*mut c_void) -> i32,
    get_error_message: unsafe extern "system" fn(*mut c_void, *mut c_char),
    start: unsafe extern "system" fn(*mut c_void) -> i32,
    stop: unsafe extern "system" fn(*mut c_void) -> i32,
    get_channels: unsafe extern "system" fn(*mut c_void, *mut i32, *mut i32) -> i32,
    get_latencies: unsafe extern "system" fn(*mut c_void, *mut i32, *mut i32) -> i32,
    get_buffer_size: unsafe extern "system" fn(*mut c_void, *mut i32, *mut i32, *mut i32, *mut i32) -> i32,
    can_sample_rate: unsafe extern "system" fn(*mut c_void, f64) -> i32,
    get_sample_rate: unsafe extern "system" fn(*mut c_void, *mut f64) -> i32,
    set_sample_rate: unsafe extern "system" fn(*mut c_void, f64) -> i32,
    get_clock_sources: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut i32) -> i32,
    set_clock_source: unsafe extern "system" fn(*mut c_void, i32) -> i32,
    get_sample_position: unsafe extern "system" fn(*mut c_void, *mut i64, *mut i64) -> i32,
    get_channel_info: unsafe extern "system" fn(*mut c_void, *mut AsioChannelInfo) -> i32,
    create_buffers: unsafe extern "system" fn(*mut c_void, *mut AsioBufferInfo, i32, i32, *const AsioCallbacks) -> i32,
    dispose_buffers: unsafe extern "system" fn(*mut c_void) -> i32,
    control_panel: unsafe extern "system" fn(*mut c_void) -> i32,
    future: unsafe extern "system" fn(*mut c_void, i32, *mut c_void) -> i32,
    output_ready: unsafe extern "system" fn(*mut c_void) -> i32,
}

#[derive(Debug, Clone)]
pub struct AsioDriverEntry {
    pub name: String,
    pub clsid_str: String,
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Enumerates all ASIO drivers registered under HKLM\SOFTWARE\ASIO (ASIO4ALL, Focusrite, Behringer, etc.).
pub fn list_asio_drivers() -> Vec<AsioDriverEntry> {
    let mut out = Vec::new();
    let root_path = to_wide("SOFTWARE\\ASIO");
    let clsid_val = to_wide("CLSID");
    let desc_val = to_wide("Description");

    unsafe {
        let mut h_asio: isize = 0;
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, root_path.as_ptr(), 0, KEY_READ, &mut h_asio) != 0 {
            return out;
        }
        let mut idx = 0u32;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let res = RegEnumKeyExW(
                h_asio,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if res != 0 {
                break;
            }
            idx += 1;
            let key_name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let mut h_sub: isize = 0;
            let sub_w = to_wide(&key_name);
            if RegOpenKeyExW(h_asio, sub_w.as_ptr(), 0, KEY_READ, &mut h_sub) == 0 {
                let mut clsid_buf = [0u16; 128];
                let mut cb = (clsid_buf.len() * 2) as u32;
                let mut rtype = 0u32;
                let ok_clsid = RegQueryValueExW(
                    h_sub,
                    clsid_val.as_ptr(),
                    std::ptr::null_mut(),
                    &mut rtype,
                    clsid_buf.as_mut_ptr() as *mut u8,
                    &mut cb,
                ) == 0;
                let mut desc_buf = [0u16; 256];
                let mut dcb = (desc_buf.len() * 2) as u32;
                let display_name = if RegQueryValueExW(
                    h_sub,
                    desc_val.as_ptr(),
                    std::ptr::null_mut(),
                    &mut rtype,
                    desc_buf.as_mut_ptr() as *mut u8,
                    &mut dcb,
                ) == 0
                {
                    let d = from_wide(&desc_buf);
                    if d.trim().is_empty() { key_name } else { d }
                } else {
                    key_name
                };
                RegCloseKey(h_sub);

                if ok_clsid {
                    let clsid_str = from_wide(&clsid_buf).trim().to_string();
                    if !clsid_str.is_empty() {
                        out.push(AsioDriverEntry {
                            name: display_name,
                            clsid_str,
                        });
                    }
                }
            }
        }
        RegCloseKey(h_asio);
    }
    out
}

struct ActiveAsioCallbackState {
    engine: Arc<Mutex<FihhlabEngine>>,
    iasio_raw: usize,
    use_output_ready: bool,
    buf_len: usize,
    in_ch_cnt: usize, // 0, 1, or 2 (sums Input 1 + Input 2 so both Mic & Hi-Z Guitar work!)
    in0_type: i32,
    in1_type: i32,
    out_l_type: i32,
    out_r_type: i32,
    in0_bufs: [usize; 2],
    in1_bufs: [usize; 2],
    out_l_bufs: [usize; 2],
    out_r_bufs: [usize; 2],
    scratch_in: Vec<f32>,
    scratch_in1: Vec<f32>,
    scratch_l: Vec<f32>,
    scratch_r: Vec<f32>,
}

static ACTIVE_ASIO_CB: Mutex<Option<ActiveAsioCallbackState>> = Mutex::new(None);
static ASIO_RESET_REQ: AtomicBool = AtomicBool::new(false);

#[inline]
unsafe fn read_asio_channel(ptr: *const c_void, sample_type: i32, dst: &mut [f32]) {
    if ptr.is_null() {
        dst.fill(0.0);
        return;
    }
    unsafe {
        match sample_type {
            ASIO_ST_FLOAT32_LSB => {
                let src = std::slice::from_raw_parts(ptr as *const f32, dst.len());
                dst.copy_from_slice(src);
            }
            ASIO_ST_FLOAT64_LSB => {
                let src = std::slice::from_raw_parts(ptr as *const f64, dst.len());
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = s as f32;
                }
            }
            ASIO_ST_INT32_LSB => {
                let src = std::slice::from_raw_parts(ptr as *const i32, dst.len());
                const SCALE: f32 = 1.0 / 2147483648.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = (s as f32) * SCALE;
                }
            }
            ASIO_ST_INT32_LSB24 => {
                let src = std::slice::from_raw_parts(ptr as *const i32, dst.len());
                const SCALE: f32 = 1.0 / 8388608.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    let s24 = (s << 8) >> 8;
                    *d = (s24 as f32) * SCALE;
                }
            }
            ASIO_ST_INT32_LSB20 => {
                let src = std::slice::from_raw_parts(ptr as *const i32, dst.len());
                const SCALE: f32 = 1.0 / 524288.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    let s20 = (s << 12) >> 12;
                    *d = (s20 as f32) * SCALE;
                }
            }
            ASIO_ST_INT32_LSB18 => {
                let src = std::slice::from_raw_parts(ptr as *const i32, dst.len());
                const SCALE: f32 = 1.0 / 131072.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    let s18 = (s << 14) >> 14;
                    *d = (s18 as f32) * SCALE;
                }
            }
            ASIO_ST_INT32_LSB16 => {
                let src = std::slice::from_raw_parts(ptr as *const i32, dst.len());
                const SCALE: f32 = 1.0 / 32768.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    let s16 = (s << 16) >> 16;
                    *d = (s16 as f32) * SCALE;
                }
            }
            ASIO_ST_INT24_LSB => {
                let src = std::slice::from_raw_parts(ptr as *const u8, dst.len() * 3);
                const SCALE: f32 = 1.0 / 8388608.0;
                for (i, d) in dst.iter_mut().enumerate() {
                    let b0 = src[i * 3] as i32;
                    let b1 = (src[i * 3 + 1] as i32) << 8;
                    let b2 = (src[i * 3 + 2] as i8 as i32) << 16;
                    *d = ((b0 | b1 | b2) as f32) * SCALE;
                }
            }
            ASIO_ST_INT16_LSB => {
                let src = std::slice::from_raw_parts(ptr as *const i16, dst.len());
                const SCALE: f32 = 1.0 / 32768.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = (s as f32) * SCALE;
                }
            }
            _ => dst.fill(0.0),
        }
    }
}

#[inline]
unsafe fn write_asio_channel(ptr: *mut c_void, sample_type: i32, src: &[f32]) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        match sample_type {
            ASIO_ST_FLOAT32_LSB => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut f32, src.len());
                dst.copy_from_slice(src);
            }
            ASIO_ST_FLOAT64_LSB => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut f64, src.len());
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = s as f64;
                }
            }
            ASIO_ST_INT32_LSB => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut i32, src.len());
                const SCALE: f32 = 2147483520.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = (s.clamp(-1.0, 1.0) * SCALE) as i32;
                }
            }
            ASIO_ST_INT32_LSB24 => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut i32, src.len());
                const SCALE: f32 = 8388607.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = (s.clamp(-1.0, 1.0) * SCALE) as i32;
                }
            }
            ASIO_ST_INT32_LSB20 => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut i32, src.len());
                const SCALE: f32 = 524287.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = (s.clamp(-1.0, 1.0) * SCALE) as i32;
                }
            }
            ASIO_ST_INT32_LSB18 => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut i32, src.len());
                const SCALE: f32 = 131071.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = (s.clamp(-1.0, 1.0) * SCALE) as i32;
                }
            }
            ASIO_ST_INT32_LSB16 => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut i32, src.len());
                const SCALE: f32 = 32767.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = (s.clamp(-1.0, 1.0) * SCALE) as i32;
                }
            }
            ASIO_ST_INT24_LSB => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut u8, src.len() * 3);
                const SCALE: f32 = 8388607.0;
                for (i, &s) in src.iter().enumerate() {
                    let v = (s.clamp(-1.0, 1.0) * SCALE) as i32;
                    dst[i * 3] = (v & 0xFF) as u8;
                    dst[i * 3 + 1] = ((v >> 8) & 0xFF) as u8;
                    dst[i * 3 + 2] = ((v >> 16) & 0xFF) as u8;
                }
            }
            ASIO_ST_INT16_LSB => {
                let dst = std::slice::from_raw_parts_mut(ptr as *mut i16, src.len());
                const SCALE: f32 = 32767.0;
                for (d, &s) in dst.iter_mut().zip(src.iter()) {
                    *d = (s.clamp(-1.0, 1.0) * SCALE) as i16;
                }
            }
            _ => {}
        }
    }
}

unsafe extern "C" fn asio_buffer_switch(double_buf_idx: i32, _direct_process: i32) {
    boost_asio_callback_thread_once();
    let idx = if double_buf_idx == 0 { 0usize } else { 1usize };
    let Ok(mut guard) = ACTIVE_ASIO_CB.try_lock() else {
        return;
    };
    let Some(st) = guard.as_mut() else {
        return;
    };
    let n = st.buf_len;
    unsafe {
        if st.in_ch_cnt >= 1 {
            read_asio_channel(st.in0_bufs[idx] as *const c_void, st.in0_type, &mut st.scratch_in[..n]);
            if st.in_ch_cnt >= 2 {
                read_asio_channel(st.in1_bufs[idx] as *const c_void, st.in1_type, &mut st.scratch_in1[..n]);
                for i in 0..n {
                    st.scratch_in[i] = (st.scratch_in[i] + st.scratch_in1[i]).clamp(-1.0, 1.0);
                }
            }
        } else {
            st.scratch_in[..n].fill(0.0);
        }
        st.scratch_l[..n].fill(0.0);
        st.scratch_r[..n].fill(0.0);

        if let Ok(mut eng) = st.engine.try_lock() {
            eng.process_audio_buffers(
                &st.scratch_in[..n],
                &mut st.scratch_l[..n],
                &mut st.scratch_r[..n],
                st.in_ch_cnt > 0,
                true,
                true,
            );
        }

        write_asio_channel(st.out_l_bufs[idx] as *mut c_void, st.out_l_type, &st.scratch_l[..n]);
        write_asio_channel(st.out_r_bufs[idx] as *mut c_void, st.out_r_type, &st.scratch_r[..n]);

        if st.use_output_ready && st.iasio_raw != 0 {
            let obj = st.iasio_raw as *mut c_void;
            let vtbl = &**(obj as *const *const IAsioVtbl);
            let _ = (vtbl.output_ready)(obj);
        }
    }
}

unsafe extern "C" fn asio_buffer_switch_time_info(
    _params: *mut c_void,
    double_buf_idx: i32,
    direct_process: i32,
) -> *mut c_void {
    unsafe { asio_buffer_switch(double_buf_idx, direct_process) };
    std::ptr::null_mut()
}

unsafe extern "C" fn asio_sample_rate_changed(_s_rate: f64) {
    ASIO_RESET_REQ.store(true, Ordering::SeqCst);
}

unsafe extern "C" fn asio_message(
    selector: i32,
    value: i32,
    _message: *mut c_void,
    _opt: *mut f64,
) -> i32 {
    match selector {
        K_ASIO_SELECTOR_SUPPORTED => match value {
            K_ASIO_ENGINE_VERSION
            | K_ASIO_RESET_REQUEST
            | K_ASIO_BUFFER_SIZE_CHANGE
            | K_ASIO_RESYNC_REQUEST
            | K_ASIO_LATENCIES_CHANGED => 1,
            _ => 0,
        },
        K_ASIO_ENGINE_VERSION => 2,
        K_ASIO_SUPPORTS_TIME_INFO => 0,
        K_ASIO_RESET_REQUEST | K_ASIO_BUFFER_SIZE_CHANGE => {
            ASIO_RESET_REQ.store(true, Ordering::SeqCst);
            1
        }
        K_ASIO_RESYNC_REQUEST | K_ASIO_LATENCIES_CHANGED => 1,
        _ => 0,
    }
}

static ASIO_CALLBACKS: AsioCallbacks = AsioCallbacks {
    buffer_switch: asio_buffer_switch,
    sample_rate_did_change: asio_sample_rate_changed,
    asio_message,
    buffer_switch_time_info: asio_buffer_switch_time_info,
};

fn choose_asio_buffer_size(preferred_buf: usize, min_sz: i32, max_sz: i32, pref_sz: i32, gran: i32) -> i32 {
    let lo = min_sz.max(32);
    let hi = max_sz.max(lo);
    let mut b = (preferred_buf as i32).clamp(lo, hi);
    if gran == 0 {
        b = pref_sz.clamp(lo, hi);
    } else if gran == -1 {
        // Power-of-two buffer sizes only (common on Focusrite / Behringer / USB ASIO)
        let mut p = 32i32;
        while p < b && p < hi {
            p *= 2;
        }
        b = p.clamp(lo, hi);
    } else if gran > 0 {
        b = lo + ((b - lo) / gran) * gran;
    }
    b.clamp(32, 4096)
}

unsafe fn setup_and_start_asio_buffers(
    iasio: *mut c_void,
    vtbl: &IAsioVtbl,
    preferred_buf: usize,
    use_driver_pref: bool,
    engine: &Arc<Mutex<FihhlabEngine>>,
) -> Result<(f32, usize), String> {
    unsafe {
        let (mut num_in, mut num_out) = (0i32, 0i32);
        if (vtbl.get_channels)(iasio, &mut num_in, &mut num_out) != 0 || num_out < 1 {
            return Err("ASIO NO OUTPUT CHANNELS".to_string());
        }

        // Prefer 48000 Hz, fallback to current driver rate or 44100 Hz
        let mut sr = 48000.0f64;
        if (vtbl.can_sample_rate)(iasio, 48000.0) == 0 {
            let _ = (vtbl.set_sample_rate)(iasio, 48000.0);
        } else if (vtbl.get_sample_rate)(iasio, &mut sr) != 0 || sr < 8000.0 {
            sr = 44100.0;
            let _ = (vtbl.set_sample_rate)(iasio, sr);
        }
        let _ = (vtbl.get_sample_rate)(iasio, &mut sr);
        if sr < 8000.0 {
            sr = 48000.0;
        }

        let (mut min_sz, mut max_sz, mut pref_sz, mut gran) = (64i32, 2048i32, 256i32, 0i32);
        let _ = (vtbl.get_buffer_size)(iasio, &mut min_sz, &mut max_sz, &mut pref_sz, &mut gran);
        let mut buf_sz = if use_driver_pref {
            pref_sz.clamp(32, 4096)
        } else {
            choose_asio_buffer_size(preferred_buf, min_sz, max_sz, pref_sz, gran)
        };

        // Open up to 2 input channels (In 1 + In 2 so both Mic XLR & Hi-Z Guitar work) + 2 stereo outputs
        let in_ch_cnt = (num_in.max(0) as usize).min(2);
        let out_ch_cnt = if num_out >= 2 { 2usize } else { 1usize };
        let mut infos = Vec::<AsioBufferInfo>::with_capacity(4);
        for c in 0..in_ch_cnt {
            infos.push(AsioBufferInfo {
                is_input: 1,
                channel_num: c as i32,
                buffers: [std::ptr::null_mut(); 2],
            });
        }
        for c in 0..out_ch_cnt {
            infos.push(AsioBufferInfo {
                is_input: 0,
                channel_num: c as i32,
                buffers: [std::ptr::null_mut(); 2],
            });
        }

        if (vtbl.create_buffers)(
            iasio,
            infos.as_mut_ptr(),
            infos.len() as i32,
            buf_sz,
            &ASIO_CALLBACKS,
        ) != 0
        {
            // Fallback to driver's preferred buffer size (e.g. ASIO4ALL / FL Studio ASIO)
            buf_sz = pref_sz.clamp(32, 4096);
            if (vtbl.create_buffers)(
                iasio,
                infos.as_mut_ptr(),
                infos.len() as i32,
                buf_sz,
                &ASIO_CALLBACKS,
            ) != 0
            {
                return Err("ASIO CREATE BUFFERS FAILED".to_string());
            }
        }
        let buf_sz_usize = buf_sz.clamp(32, 4096) as usize;

        let query_type = |is_in: i32, ch: i32| -> i32 {
            let mut ci = AsioChannelInfo {
                channel: ch,
                is_input: is_in,
                is_active: 0,
                channel_group: 0,
                sample_type: ASIO_ST_INT32_LSB,
                name: [0; 32],
            };
            let _ = (vtbl.get_channel_info)(iasio, &mut ci);
            ci.sample_type
        };

        let in0_type = if in_ch_cnt >= 1 { query_type(1, 0) } else { ASIO_ST_FLOAT32_LSB };
        let in1_type = if in_ch_cnt >= 2 { query_type(1, 1) } else { ASIO_ST_FLOAT32_LSB };
        let out_l_type = query_type(0, 0);
        let out_r_type = if out_ch_cnt == 2 { query_type(0, 1) } else { out_l_type };

        let in0_bufs = if in_ch_cnt >= 1 {
            [infos[0].buffers[0] as usize, infos[0].buffers[1] as usize]
        } else {
            [0, 0]
        };
        let in1_bufs = if in_ch_cnt >= 2 {
            [infos[1].buffers[0] as usize, infos[1].buffers[1] as usize]
        } else {
            [0, 0]
        };
        let out_l_idx = in_ch_cnt;
        let out_r_idx = if out_ch_cnt == 2 { out_l_idx + 1 } else { out_l_idx };
        let out_l_bufs = [infos[out_l_idx].buffers[0] as usize, infos[out_l_idx].buffers[1] as usize];
        let out_r_bufs = [infos[out_r_idx].buffers[0] as usize, infos[out_r_idx].buffers[1] as usize];

        let use_output_ready = (vtbl.output_ready)(iasio) == 0;
        let (mut in_lat, mut out_lat) = (0i32, 0i32);
        let _ = (vtbl.get_latencies)(iasio, &mut in_lat, &mut out_lat);

        if let Ok(mut eng) = engine.lock() {
            eng.set_sample_rate(sr as f32);
            eng.rec_latency_samples = (in_lat.max(0) + out_lat.max(0)) as usize;
        }

        if let Ok(mut cb) = ACTIVE_ASIO_CB.lock() {
            *cb = Some(ActiveAsioCallbackState {
                engine: engine.clone(),
                iasio_raw: iasio as usize,
                use_output_ready,
                buf_len: buf_sz_usize,
                in_ch_cnt,
                in0_type,
                in1_type,
                out_l_type,
                out_r_type,
                in0_bufs,
                in1_bufs,
                out_l_bufs,
                out_r_bufs,
                scratch_in: vec![0.0; buf_sz_usize],
                scratch_in1: vec![0.0; buf_sz_usize],
                scratch_l: vec![0.0; buf_sz_usize],
                scratch_r: vec![0.0; buf_sz_usize],
            });
        }

        if (vtbl.start)(iasio) != 0 {
            if let Ok(mut cb) = ACTIVE_ASIO_CB.lock() {
                *cb = None;
            }
            let _ = (vtbl.dispose_buffers)(iasio);
            return Err("ASIO START FAILED".to_string());
        }

        Ok((sr as f32, buf_sz_usize))
    }
}

pub struct NativeAsioStream {
    stop_flag: Arc<AtomicBool>,
    open_panel_flag: Arc<AtomicBool>,
    paused_for_panel: Arc<AtomicBool>,
    resume_panel_flag: Arc<AtomicBool>,
    live_buf_size: Arc<AtomicUsize>,
    live_sample_rate: Arc<AtomicU32>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub sample_rate: f32,
    pub buffer_size: usize,
    pub driver_name: String,
}

impl NativeAsioStream {
    pub fn current_buffer_size(&self) -> usize {
        self.live_buf_size.load(Ordering::Relaxed)
    }

    pub fn current_sample_rate(&self) -> f32 {
        self.live_sample_rate.load(Ordering::Relaxed) as f32
    }

    pub fn start(
        driver_name_pref: &str,
        preferred_buf: usize,
        engine: Arc<Mutex<FihhlabEngine>>,
    ) -> Result<Self, String> {
        let drivers = list_asio_drivers();
        if drivers.is_empty() {
            return Err("NO ASIO DRIVERS INSTALLED".to_string());
        }
        let chosen = drivers
            .iter()
            .find(|d| d.name.eq_ignore_ascii_case(driver_name_pref))
            .or_else(|| drivers.iter().find(|d| d.name.to_ascii_lowercase().contains("asio4all")))
            .unwrap_or(&drivers[0])
            .clone();

        let stop_flag = Arc::new(AtomicBool::new(false));
        let open_panel_flag = Arc::new(AtomicBool::new(false));
        let paused_for_panel = Arc::new(AtomicBool::new(false));
        let resume_panel_flag = Arc::new(AtomicBool::new(false));
        let live_buf_size = Arc::new(AtomicUsize::new(preferred_buf.clamp(32, 4096)));
        let live_sample_rate = Arc::new(AtomicU32::new(48000));
        let stop_clone = stop_flag.clone();
        let panel_clone = open_panel_flag.clone();
        let paused_clone = paused_for_panel.clone();
        let resume_clone = resume_panel_flag.clone();
        let live_buf_clone = live_buf_size.clone();
        let live_sr_clone = live_sample_rate.clone();
        let (init_tx, init_rx) = mpsc::channel::<Result<(f32, usize, String), String>>();

        let handle = std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
                ASIO_RESET_REQ.store(false, Ordering::SeqCst);

                let clsid_w = to_wide(&chosen.clsid_str);
                let mut clsid = Guid { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
                if CLSIDFromString(clsid_w.as_ptr(), &mut clsid) != 0 {
                    let _ = init_tx.send(Err("INVALID ASIO CLSID".to_string()));
                    CoUninitialize();
                    return;
                }

                let mut iasio: *mut c_void = std::ptr::null_mut();
                let hr = CoCreateInstance(
                    &clsid,
                    std::ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &clsid,
                    &mut iasio,
                );
                if hr != 0 || iasio.is_null() {
                    let _ = init_tx.send(Err(format!("ASIO COM INIT FAILED (0x{:X})", hr as u32)));
                    CoUninitialize();
                    return;
                }

                let mut vtbl = &**(iasio as *const *const IAsioVtbl);
                if (vtbl.init)(iasio, GetDesktopWindow()) == 0 {
                    (vtbl.release)(iasio);
                    let _ = init_tx.send(Err("ASIO DRIVER INIT FAILED".to_string()));
                    CoUninitialize();
                    return;
                }

                match setup_and_start_asio_buffers(iasio, vtbl, preferred_buf, false, &engine) {
                    Ok((sr, buf_sz_usize)) => {
                        live_buf_clone.store(buf_sz_usize, Ordering::Relaxed);
                        live_sr_clone.store(sr.round() as u32, Ordering::Relaxed);
                        let _ = init_tx.send(Ok((sr, buf_sz_usize, chosen.name.clone())));
                    }
                    Err(e) => {
                        (vtbl.release)(iasio);
                        let _ = init_tx.send(Err(e));
                        CoUninitialize();
                        return;
                    }
                }

                // Keep STA COM apartment alive, pump messages (ASIO4ALL tray + Control Panel),
                // release WDM pins while the panel is open (no hourglass!), and honor kAsioResetRequest.
                let mut msg = [0u8; 64];
                while !stop_clone.load(Ordering::Relaxed) {
                    if panel_clone.swap(false, Ordering::SeqCst) {
                        // Release WDM pins so ASIO4ALL allows freely toggling any mic/speaker (no hourglass!)
                        if !paused_clone.swap(true, Ordering::SeqCst) {
                            let _ = (vtbl.stop)(iasio);
                            if let Ok(mut cb) = ACTIVE_ASIO_CB.lock() {
                                *cb = None;
                            }
                            let _ = (vtbl.dispose_buffers)(iasio);
                        }
                        ASIO_RESET_REQ.store(false, Ordering::SeqCst);
                        let _ = (vtbl.control_panel)(iasio);
                    }
                    if resume_clone.swap(false, Ordering::SeqCst) {
                        ASIO_RESET_REQ.store(false, Ordering::SeqCst);
                        if paused_clone.swap(false, Ordering::SeqCst) {
                            if let Ok((new_sr, new_buf)) =
                                setup_and_start_asio_buffers(iasio, vtbl, preferred_buf, true, &engine)
                            {
                                live_buf_clone.store(new_buf, Ordering::Relaxed);
                                live_sr_clone.store(new_sr.round() as u32, Ordering::Relaxed);
                            }
                        }
                    }
                    if !paused_clone.load(Ordering::Relaxed) && ASIO_RESET_REQ.swap(false, Ordering::SeqCst) {
                        let _ = (vtbl.stop)(iasio);
                        if let Ok(mut cb) = ACTIVE_ASIO_CB.lock() {
                            *cb = None;
                        }
                        let _ = (vtbl.dispose_buffers)(iasio);
                        (vtbl.release)(iasio);
                        // Full fresh CoCreateInstance + init so ASIO4ALL commits any WDM device or buffer change!
                        iasio = std::ptr::null_mut();
                        if CoCreateInstance(
                            &clsid,
                            std::ptr::null_mut(),
                            CLSCTX_INPROC_SERVER,
                            &clsid,
                            &mut iasio,
                        ) == 0
                            && !iasio.is_null()
                        {
                            vtbl = &**(iasio as *const *const IAsioVtbl);
                            if (vtbl.init)(iasio, GetDesktopWindow()) != 0 {
                                if let Ok((new_sr, new_buf)) =
                                    setup_and_start_asio_buffers(iasio, vtbl, preferred_buf, true, &engine)
                                {
                                    live_buf_clone.store(new_buf, Ordering::Relaxed);
                                    live_sr_clone.store(new_sr.round() as u32, Ordering::Relaxed);
                                }
                            }
                        } else {
                            break;
                        }
                    }
                    while PeekMessageW(msg.as_mut_ptr() as *mut c_void, std::ptr::null_mut(), 0, 0, 1) != 0 {
                        TranslateMessage(msg.as_ptr() as *const c_void);
                        DispatchMessageW(msg.as_ptr() as *const c_void);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }

                let _ = (vtbl.stop)(iasio);
                if let Ok(mut cb) = ACTIVE_ASIO_CB.lock() {
                    *cb = None;
                }
                let _ = (vtbl.dispose_buffers)(iasio);
                (vtbl.release)(iasio);
                CoUninitialize();
            }
        });

        match init_rx.recv_timeout(std::time::Duration::from_secs(5)) {
            Ok(Ok((sr, buf_sz, name))) => Ok(Self {
                stop_flag,
                open_panel_flag,
                paused_for_panel,
                resume_panel_flag,
                live_buf_size,
                live_sample_rate,
                thread: Some(handle),
                sample_rate: sr,
                buffer_size: buf_sz,
                driver_name: name,
            }),
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                stop_flag.store(true, Ordering::SeqCst);
                Err("ASIO INIT TIMEOUT".to_string())
            }
        }
    }

    pub fn open_control_panel(&self) {
        self.open_panel_flag.store(true, Ordering::SeqCst);
    }

    pub fn is_paused_for_panel(&self) -> bool {
        self.paused_for_panel.load(Ordering::Relaxed)
    }

    pub fn resume_from_panel(&self) {
        self.resume_panel_flag.store(true, Ordering::SeqCst);
    }
}

impl Drop for NativeAsioStream {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
