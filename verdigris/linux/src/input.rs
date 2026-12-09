//! `xinput1_4.dll` / `xinput1_3.dll` / `xinput9_1_0.dll` translation backed by
//! Linux joystick devices (`/dev/input/js0..js3`).

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::sync::{Mutex, OnceLock};

use crate::sys;
use crate::translate::{Category, Export, Translation};

const ERROR_SUCCESS: u32 = 0;
const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XinputGamepad {
    pub buttons: u16,
    pub left_trigger: u8,
    pub right_trigger: u8,
    pub thumb_lx: i16,
    pub thumb_ly: i16,
    pub thumb_rx: i16,
    pub thumb_ry: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XinputState {
    pub packet_number: u32,
    pub gamepad: XinputGamepad,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XinputVibration {
    pub left_motor_speed: u16,
    pub right_motor_speed: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XinputCapabilities {
    pub ty: u8,
    pub sub_type: u8,
    pub flags: u16,
    pub gamepad: XinputGamepad,
    pub vibration: XinputVibration,
}

struct PadSlot {
    file: Option<File>,
    packet: u32,
    gamepad: XinputGamepad,
}

struct PadManager {
    enabled: bool,
    slots: [PadSlot; 4],
}

fn pads() -> &'static Mutex<PadManager> {
    static PM: OnceLock<Mutex<PadManager>> = OnceLock::new();
    PM.get_or_init(|| Mutex::new(PadManager {
        enabled: true,
        slots: [
            PadSlot { file: None, packet: 0, gamepad: XinputGamepad::default() },
            PadSlot { file: None, packet: 0, gamepad: XinputGamepad::default() },
            PadSlot { file: None, packet: 0, gamepad: XinputGamepad::default() },
            PadSlot { file: None, packet: 0, gamepad: XinputGamepad::default() },
        ],
    }))
}

fn map_button(btn: u8) -> u16 {
    match btn {
        0 => 0x1000, // A
        1 => 0x2000, // B
        2 => 0x4000, // X
        3 => 0x8000, // Y
        4 => 0x0100, // LB
        5 => 0x0200, // RB
        6 => 0x0020, // Back
        7 => 0x0010, // Start
        8 => 0x0040, // LThumb
        9 => 0x0080, // RThumb
        _ => 0,
    }
}

pub extern "win64" fn xinput_get_state(idx: u32, out: *mut XinputState) -> u32 {
    if out.is_null() || idx >= 4 {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let mut pm = pads().lock().unwrap();
    if !pm.enabled {
        unsafe { out.write_unaligned(XinputState::default()) };
        return ERROR_SUCCESS;
    }
    let slot = &mut pm.slots[idx as usize];
    if slot.file.is_none() {
        let path = format!("/dev/input/js{}", idx);
        if let Ok(f) = OpenOptions::new().read(true).open(&path) {
            unsafe {
                let flags = sys::fcntl(f.as_raw_fd(), sys::F_GETFL);
                if flags >= 0 {
                    sys::fcntl(f.as_raw_fd(), sys::F_SETFL, flags | sys::O_NONBLOCK);
                }
            }
            slot.file = Some(f);
        } else {
            return ERROR_DEVICE_NOT_CONNECTED;
        }
    }
    if let Some(ref mut f) = slot.file {
        let mut buf = [0u8; 8];
        while let Ok(8) = f.read(&mut buf) {
            let value = i16::from_le_bytes([buf[4], buf[5]]);
            let kind = buf[6] & 0x7F;
            let num = buf[7];
            slot.packet = slot.packet.wrapping_add(1);
            if kind == 1 {
                let bit = map_button(num);
                if value != 0 {
                    slot.gamepad.buttons |= bit;
                } else {
                    slot.gamepad.buttons &= !bit;
                }
            } else if kind == 2 {
                match num {
                    0 => slot.gamepad.thumb_lx = value,
                    1 => slot.gamepad.thumb_ly = value.saturating_neg(),
                    2 => slot.gamepad.left_trigger = ((i32::from(value) + 32768) >> 8).clamp(0, 255) as u8,
                    3 => slot.gamepad.thumb_rx = value,
                    4 => slot.gamepad.thumb_ry = value.saturating_neg(),
                    5 => slot.gamepad.right_trigger = ((i32::from(value) + 32768) >> 8).clamp(0, 255) as u8,
                    _ => {}
                }
            }
        }
    }
    unsafe {
        out.write_unaligned(XinputState {
            packet_number: slot.packet,
            gamepad: slot.gamepad,
        });
    }
    ERROR_SUCCESS
}

pub extern "win64" fn xinput_set_state(idx: u32, _vib: *const XinputVibration) -> u32 {
    if idx >= 4 {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let pm = pads().lock().unwrap();
    if pm.slots[idx as usize].file.is_some() {
        ERROR_SUCCESS
    } else {
        ERROR_DEVICE_NOT_CONNECTED
    }
}

pub extern "win64" fn xinput_get_capabilities(
    idx: u32,
    _flags: u32,
    caps: *mut XinputCapabilities,
) -> u32 {
    if idx >= 4 || caps.is_null() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    let path = format!("/dev/input/js{}", idx);
    if !std::path::Path::new(&path).exists() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    unsafe {
        caps.write_unaligned(XinputCapabilities {
            ty: 1,
            sub_type: 1,
            flags: 0,
            gamepad: XinputGamepad::default(),
            vibration: XinputVibration::default(),
        });
    }
    ERROR_SUCCESS
}

pub extern "win64" fn xinput_enable(enable: i32) {
    pads().lock().unwrap().enabled = enable != 0;
}

pub struct InputTranslation;

impl Translation for InputTranslation {
    fn id(&self) -> &str {
        "xinput"
    }
    fn description(&self) -> &str {
        "XInput controller translation backed by Linux /dev/input/js* devices"
    }
    fn category(&self) -> Category {
        Category::Input
    }
    fn dlls(&self) -> Vec<&str> {
        vec!["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"]
    }
    fn exports(&self) -> Vec<Export> {
        let mut out = Vec::new();
        for dll in ["xinput1_4.dll", "xinput1_3.dll", "xinput9_1_0.dll"] {
            out.push(Export::named(dll, "XInputGetState", xinput_get_state as *const () as usize));
            out.push(Export::named(dll, "XInputSetState", xinput_set_state as *const () as usize));
            out.push(Export::named(dll, "XInputGetCapabilities", xinput_get_capabilities as *const () as usize));
            out.push(Export::named(dll, "XInputEnable", xinput_enable as *const () as usize));
        }
        out
    }
}
