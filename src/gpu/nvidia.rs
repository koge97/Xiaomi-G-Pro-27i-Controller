//! NVIDIA: NVAPI.
use super::{as_function, Library, Port, Ptr};
use crate::monitor::Link;
use crate::protocol::{answer, edid_product};
use std::ffi::c_char;
use std::ptr::null_mut;
use std::sync::OnceLock;

/// NV_I2C_INFO, version 3.
#[repr(C)]
struct Transfer {
    version: u32,
    output: u32,
    is_ddc: u8,
    address: u8,
    register: *mut u8,
    register_size: u32,
    data: *mut u8,
    size: u32,
    speed: u32,
    speed_khz: u32,
    port: u8,
    port_given: u32,
}
/// NV_EDID, version 3.
#[repr(C)]
struct Edid {
    version: u32,
    data: [u8; 256],
    size: u32,
    id: u32,
    offset: u32,
}
const _: () = assert!(size_of::<Transfer>() == 64 && size_of::<Edid>() == 272);

fn version<T>(n: u32) -> u32 {
    n << 16 | size_of::<T>() as u32
}

struct Api {
    list: unsafe extern "C" fn(*mut Ptr, *mut i32) -> i32,
    outputs: unsafe extern "C" fn(Ptr, *mut u32) -> i32,
    edid: unsafe extern "C" fn(Ptr, u32, *mut Edid) -> i32,
    read: unsafe extern "C" fn(Ptr, *mut Transfer) -> i32,
    write: unsafe extern "C" fn(Ptr, *mut Transfer) -> i32,
    output_id: unsafe extern "C" fn(Ptr, u32, *mut u32) -> i32,
    name_id: unsafe extern "C" fn(*const c_char, *mut u32) -> i32,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let query: unsafe extern "C" fn(u32) -> Ptr = Library::open("nvapi64.dll")?.get(c"nvapi_QueryInterface")?;
        let start: unsafe extern "C" fn() -> i32 = as_function(query(0x0150_E828))?;
        if start() != 0 {
            return None;
        }
        Some(Api {
            list: as_function(query(0xE5AC_921F))?,
            outputs: as_function(query(0xE3E8_9B6F))?,
            edid: as_function(query(0x37D3_2E69))?,
            read: as_function(query(0x2FDE_12C5))?,
            write: as_function(query(0xE812_EB07))?,
            output_id: as_function(query(0x08F2_BAB4))?,
            name_id: as_function(query(0xAE45_7190))?,
        })
    })
    .as_ref()
}

/// Identifier of a Windows display (`\\.\DISPLAYn`), if NVIDIA drives it.
pub fn display_id(name: &std::ffi::CStr) -> Option<u32> {
    let mut id = 0;
    (unsafe { (api()?.name_id)(name.as_ptr(), &mut id) } == 0 && id != 0).then_some(id)
}

pub fn find() -> Vec<Port> {
    let mut ports = Vec::new();
    let Some(api) = api() else { return ports };
    let (mut gpus, mut n) = ([null_mut(); 64], 0);
    if unsafe { (api.list)(gpus.as_mut_ptr(), &mut n) } != 0 {
        return ports;
    }
    for &gpu in gpus.iter().take(n.max(0) as usize) {
        let mut active = 0u32;
        if unsafe { (api.outputs)(gpu, &mut active) } != 0 {
            continue;
        }
        while active != 0 {
            let output = active & active.wrapping_neg();
            active ^= output;
            let mut edid = Edid { version: version::<Edid>(3), data: [0; 256], size: 0, id: 0, offset: 0 };
            if unsafe { (api.edid)(gpu, output, &mut edid) } != 0 {
                continue;
            }
            let Some(product) = edid_product(&edid.data) else { continue };
            let mut key = 0;
            let named = unsafe { (api.output_id)(gpu, output, &mut key) } == 0 && key != 0;
            ports.push(Port {
                key: if named { key } else { output },
                product,
                gpu: "NVIDIA",
                place: [1, gpu as usize, output as usize],
                link: Box::new(Nvidia { api, gpu, output, address: None }),
            });
        }
    }
    ports
}

struct Nvidia {
    api: &'static Api,
    gpu: Ptr,
    output: u32,
    /// Drivers disagree on the address for reading: settled by the first answer that makes sense.
    address: Option<u8>,
}

impl Nvidia {
    fn transfer(&self, address: u8, data: &mut [u8]) -> Transfer {
        Transfer {
            version: version::<Transfer>(3),
            output: self.output,
            is_ddc: 1,
            address,
            register: null_mut(),
            register_size: 0,
            data: data.as_mut_ptr(),
            size: data.len() as u32,
            speed: 0xFFFF, // deprecated field: speed_khz rules, and 0 is the default speed
            speed_khz: 0,
            port: 0,
            port_given: 0,
        }
    }
    fn receive_from(&self, address: u8, buffer: &mut [u8]) -> bool {
        buffer.fill(0);
        let mut t = self.transfer(address, buffer);
        unsafe { (self.api.read)(self.gpu, &mut t) == 0 }
    }
}

impl Link for Nvidia {
    fn send(&mut self, message: &[u8]) -> bool {
        // The driver wants the sender byte (0x51) as if it were a register number.
        let (mut sender, mut rest) = ([message[1]], message[2..].to_vec());
        let mut t = self.transfer(message[0], &mut rest);
        t.register = sender.as_mut_ptr();
        t.register_size = 1;
        unsafe { (self.api.write)(self.gpu, &mut t) == 0 }
    }
    fn receive(&mut self, buffer: &mut [u8]) -> bool {
        if let Some(a) = self.address {
            return self.receive_from(a, buffer);
        }
        for a in [0x6F, 0x6E] {
            if self.receive_from(a, buffer) && answer(buffer).is_some() {
                self.address = Some(a);
                return true;
            }
        }
        false
    }
}
