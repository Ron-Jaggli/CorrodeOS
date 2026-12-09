//! `winmm.dll` translation: multimedia timers (`timeGetTime`, `timeBeginPeriod`,
//! `timeSetEvent`/`timeKillEvent`) and `waveOut*` PCM playback via lazy PulseAudio
//! (`libpulse-simple.so.0`) or headless drain sink.

use std::collections::HashMap;
use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::display;
use crate::process;
use crate::sys::SharedLib;
use crate::translate::{Category, Export, Translation};

const CALLBACK_FUNCTION: u32 = 0x0003_0000;
const WHDR_DONE: u32 = 1;
const WHDR_PREPARED: u32 = 2;

#[repr(C)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
}

#[repr(C)]
pub struct WaveHdr {
    pub data: *const u8,
    pub buffer_length: u32,
    pub bytes_recorded: u32,
    pub user: usize,
    pub flags: u32,
    pub loops: u32,
    pub next: *mut WaveHdr,
    pub reserved: usize,
}

#[repr(C)]
struct PaSampleSpec {
    format: i32,
    rate: u32,
    channels: u8,
}

struct PulseHandle {
    lib: Arc<SharedLib>,
    pa: *mut c_void,
}

unsafe impl Send for PulseHandle {}
unsafe impl Sync for PulseHandle {}

impl PulseHandle {
    fn open(rate: u32, channels: u16, bits: u16) -> Option<Self> {
        if display::is_headless() {
            return None;
        }
        let lib = Arc::new(SharedLib::open("libpulse-simple.so.0").ok()?);
        type NewFn = unsafe extern "C" fn(
            *const c_char,
            *const c_char,
            i32,
            *const c_char,
            *const c_char,
            *const PaSampleSpec,
            *const c_void,
            *const c_void,
            *mut c_int,
        ) -> *mut c_void;
        let new_fn: NewFn = unsafe { lib.sym("pa_simple_new") }?;
        let fmt = if bits == 32 { 5 } else { 3 }; // PA_SAMPLE_FLOAT32LE / PA_SAMPLE_S16LE
        let spec = PaSampleSpec {
            format: fmt,
            rate: rate.max(8000),
            channels: channels.clamp(1, 8) as u8,
        };
        let app = c"Verdigris".as_ptr();
        let stream = c"Audio".as_ptr();
        let mut err = 0;
        let pa = unsafe {
            new_fn(
                std::ptr::null(),
                app,
                1, // PA_STREAM_PLAYBACK
                std::ptr::null(),
                stream,
                &spec,
                std::ptr::null(),
                std::ptr::null(),
                &mut err,
            )
        };
        if pa.is_null() {
            None
        } else {
            Some(Self { lib, pa })
        }
    }

    fn write(&self, bytes: &[u8]) {
        type WriteFn = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
        if let Some(wfn) = unsafe { self.lib.sym::<WriteFn>("pa_simple_write") } {
            let mut err = 0;
            let _ = unsafe { wfn(self.pa, bytes.as_ptr().cast(), bytes.len(), &mut err) };
        }
    }
}

impl Drop for PulseHandle {
    fn drop(&mut self) {
        type FreeFn = unsafe extern "C" fn(*mut c_void);
        if let Some(ffn) = unsafe { self.lib.sym::<FreeFn>("pa_simple_free") } {
            unsafe { ffn(self.pa) };
        }
    }
}

struct WaveStream {
    pa: Option<PulseHandle>,
    callback: usize,
    instance: usize,
    cb_flags: u32,
    volume: u32,
}

#[derive(Default)]
struct AudioState {
    next_wave: usize,
    waves: HashMap<usize, WaveStream>,
    next_timer: u32,
    timers: HashMap<u32, Arc<AtomicBool>>,
}

fn state() -> &'static Mutex<AudioState> {
    static ST: OnceLock<Mutex<AudioState>> = OnceLock::new();
    ST.get_or_init(|| Mutex::new(AudioState::default()))
}

pub extern "win64" fn time_get_time() -> u32 {
    (process::now_ns() / 1_000_000) as u32
}

pub extern "win64" fn time_begin_period(_period: u32) -> u32 {
    0
}
pub extern "win64" fn time_end_period(_period: u32) -> u32 {
    0
}

pub extern "win64" fn time_get_dev_caps(caps: *mut u32, size: u32) -> u32 {
    if !caps.is_null() && size >= 8 {
        unsafe {
            caps.write_unaligned(1);
            caps.add(1).write_unaligned(1000);
        }
    }
    0
}

pub extern "win64" fn time_set_event(
    delay: u32,
    _res: u32,
    callback: usize,
    user: usize,
    fu_event: u32,
) -> u32 {
    if callback == 0 || delay == 0 {
        return 0;
    }
    let periodic = (fu_event & 1) != 0;
    let cancel = Arc::new(AtomicBool::new(false));
    let id = {
        let mut st = state().lock().unwrap();
        st.next_timer += 1;
        let id = st.next_timer;
        st.timers.insert(id, cancel.clone());
        id
    };
    let dur = std::time::Duration::from_millis(delay.max(1) as u64);
    std::thread::spawn(move || {
        type TimerCb = extern "win64" fn(u32, u32, usize, usize, usize);
        let f: TimerCb = unsafe { std::mem::transmute(callback) };
        loop {
            std::thread::sleep(dur);
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            f(id, 0, user, 0, 0);
            if !periodic {
                break;
            }
        }
    });
    id
}

pub extern "win64" fn time_kill_event(id: u32) -> u32 {
    if let Some(cancel) = state().lock().unwrap().timers.remove(&id) {
        cancel.store(true, Ordering::Relaxed);
    }
    0
}

pub extern "win64" fn wave_out_get_num_devs() -> u32 {
    1
}

pub extern "win64" fn wave_out_get_dev_caps_w(_id: usize, caps: *mut u8, size: u32) -> u32 {
    if !caps.is_null() && size >= 84 {
        unsafe {
            std::ptr::write_bytes(caps, 0, size as usize);
            (caps.add(4) as *mut u32).write_unaligned(0x100); // vDriverVersion
            let _ = crate::k32::put_utf16("Verdigris Audio", 32, caps.add(8).cast());
            (caps.add(72) as *mut u32).write_unaligned(0xFFF); // dwFormats
            (caps.add(76) as *mut u16).write_unaligned(2); // wChannels
        }
    } else if !caps.is_null() && size > 0 {
        unsafe { std::ptr::write_bytes(caps, 0, size as usize) };
    }
    0
}

pub extern "win64" fn wave_out_open(
    out: *mut usize,
    _dev_id: u32,
    fmt: *const WaveFormatEx,
    callback: usize,
    instance: usize,
    fdw_open: u32,
) -> u32 {
    if out.is_null() || fmt.is_null() {
        return 11; // MMSYSERR_INVALPARAM
    }
    let f = unsafe { fmt.read_unaligned() };
    let pa = PulseHandle::open(f.samples_per_sec, f.channels, f.bits_per_sample);
    let mut st = state().lock().unwrap();
    st.next_wave += 1;
    let h = 0x6000_0000 + st.next_wave;
    st.waves.insert(
        h,
        WaveStream {
            pa,
            callback,
            instance,
            cb_flags: fdw_open,
            volume: 0xFFFF_FFFF,
        },
    );
    unsafe { out.write_unaligned(h) };
    0
}

pub extern "win64" fn wave_out_close(h: usize) -> u32 {
    state().lock().unwrap().waves.remove(&h);
    0
}

pub extern "win64" fn wave_out_prepare_header(_h: usize, hdr: *mut WaveHdr, _sz: u32) -> u32 {
    if !hdr.is_null() {
        unsafe { (*hdr).flags |= WHDR_PREPARED };
    }
    0
}

pub extern "win64" fn wave_out_unprepare_header(_h: usize, hdr: *mut WaveHdr, _sz: u32) -> u32 {
    if !hdr.is_null() {
        unsafe { (*hdr).flags &= !WHDR_PREPARED };
    }
    0
}

pub extern "win64" fn wave_out_write(h: usize, hdr: *mut WaveHdr, _sz: u32) -> u32 {
    if hdr.is_null() {
        return 11;
    }
    let (data, len) = unsafe { ((*hdr).data, (*hdr).buffer_length as usize) };
    let mut had_pa = false;
    if !data.is_null() && len > 0 {
        let bytes = unsafe { std::slice::from_raw_parts(data, len) };
        let st = state().lock().unwrap();
        if let Some(w) = st.waves.get(&h) {
            if let Some(ref pa) = w.pa {
                pa.write(bytes);
                had_pa = true;
            }
        }
    }
    if !had_pa && len > 0 {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    unsafe { (*hdr).flags |= WHDR_DONE };
    let cb = state().lock().unwrap().waves.get(&h).map(|w| (w.callback, w.instance, w.cb_flags));
    if let Some((fn_addr, inst, flags)) = cb {
        const CALLBACK_EVENT: u32 = 0x0005_0000;
        if fn_addr != 0 && (flags & 0x0007_0000) == CALLBACK_FUNCTION {
            type WaveCb = extern "win64" fn(usize, u32, usize, usize, usize);
            let f: WaveCb = unsafe { std::mem::transmute(fn_addr) };
            f(h, 0x3BD, inst, hdr as usize, 0); // WOM_DONE
        } else if fn_addr != 0 && (flags & 0x0007_0000) == CALLBACK_EVENT {
            crate::process::set_event(fn_addr as isize);
        }
    }
    0
}

pub extern "win64" fn wave_in_get_num_devs() -> u32 {
    0
}
pub extern "win64" fn wave_in_get_dev_caps_w(_id: usize, caps: *mut u8, size: u32) -> u32 {
    if !caps.is_null() && size > 0 {
        unsafe { std::ptr::write_bytes(caps, 0, size as usize) };
    }
    2 // MMSYSERR_BADDEVICEID
}
pub extern "win64" fn wave_in_open(
    _out: *mut usize,
    _dev: u32,
    _fmt: *const WaveFormatEx,
    _cb: usize,
    _inst: usize,
    _flags: u32,
) -> u32 {
    2
}
pub extern "win64" fn wave_in_ok(_h: usize) -> u32 {
    0
}
pub extern "win64" fn wave_in_hdr(_h: usize, _hdr: *mut WaveHdr, _sz: u32) -> u32 {
    0
}

pub extern "win64" fn wave_out_ok(_h: usize) -> u32 {
    0
}

pub extern "win64" fn wave_out_set_volume(h: usize, vol: u32) -> u32 {
    if let Some(w) = state().lock().unwrap().waves.get_mut(&h) {
        w.volume = vol;
    }
    0
}

pub extern "win64" fn wave_out_get_volume(h: usize, out: *mut u32) -> u32 {
    if !out.is_null() {
        let vol = state()
            .lock()
            .unwrap()
            .waves
            .get(&h)
            .map(|w| w.volume)
            .unwrap_or(0xFFFF_FFFF);
        unsafe { out.write_unaligned(vol) };
    }
    0
}

pub struct AudioTranslation;

impl Translation for AudioTranslation {
    fn id(&self) -> &str {
        "winmm"
    }
    fn description(&self) -> &str {
        "Multimedia timers and waveOut PCM playback via PulseAudio / headless sink"
    }
    fn category(&self) -> Category {
        Category::Audio
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["winmm.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        vec![
            Export::named("winmm.dll", "timeGetTime", time_get_time as *const () as usize),
            Export::named("winmm.dll", "timeBeginPeriod", time_begin_period as *const () as usize),
            Export::named("winmm.dll", "timeEndPeriod", time_end_period as *const () as usize),
            Export::named("winmm.dll", "timeGetDevCaps", time_get_dev_caps as *const () as usize),
            Export::named("winmm.dll", "timeSetEvent", time_set_event as *const () as usize),
            Export::named("winmm.dll", "timeKillEvent", time_kill_event as *const () as usize),
            Export::named("winmm.dll", "waveOutGetNumDevs", wave_out_get_num_devs as *const () as usize),
            Export::named("winmm.dll", "waveOutGetDevCapsW", wave_out_get_dev_caps_w as *const () as usize),
            Export::named("winmm.dll", "waveOutGetDevCapsA", wave_out_get_dev_caps_w as *const () as usize),
            Export::named("winmm.dll", "waveOutOpen", wave_out_open as *const () as usize),
            Export::named("winmm.dll", "waveOutClose", wave_out_close as *const () as usize),
            Export::named("winmm.dll", "waveOutPrepareHeader", wave_out_prepare_header as *const () as usize),
            Export::named("winmm.dll", "waveOutUnprepareHeader", wave_out_unprepare_header as *const () as usize),
            Export::named("winmm.dll", "waveOutWrite", wave_out_write as *const () as usize),
            Export::named("winmm.dll", "waveOutReset", wave_out_ok as *const () as usize),
            Export::named("winmm.dll", "waveOutPause", wave_out_ok as *const () as usize),
            Export::named("winmm.dll", "waveOutRestart", wave_out_ok as *const () as usize),
            Export::named("winmm.dll", "waveOutSetVolume", wave_out_set_volume as *const () as usize),
            Export::named("winmm.dll", "waveOutGetVolume", wave_out_get_volume as *const () as usize),
            Export::named("winmm.dll", "waveInGetNumDevs", wave_in_get_num_devs as *const () as usize),
            Export::named("winmm.dll", "waveInGetDevCapsW", wave_in_get_dev_caps_w as *const () as usize),
            Export::named("winmm.dll", "waveInOpen", wave_in_open as *const () as usize),
            Export::named("winmm.dll", "waveInClose", wave_in_ok as *const () as usize),
            Export::named("winmm.dll", "waveInPrepareHeader", wave_in_hdr as *const () as usize),
            Export::named("winmm.dll", "waveInUnprepareHeader", wave_in_hdr as *const () as usize),
            Export::named("winmm.dll", "waveInAddBuffer", wave_in_hdr as *const () as usize),
            Export::named("winmm.dll", "waveInStart", wave_in_ok as *const () as usize),
            Export::named("winmm.dll", "waveInStop", wave_in_ok as *const () as usize),
            Export::named("winmm.dll", "waveInReset", wave_in_ok as *const () as usize),
        ]
    }
}
