//! AMD: ADL, written from the public headers and DDCBlockAccess sample of AMD's Display Library.
//! Not tested on AMD hardware.
use super::{Library, Port, Ptr};
use crate::display::Screen;
use crate::monitor::Link;
use crate::protocol::edid_product;
use std::ptr::null_mut;
use std::sync::OnceLock;

const ADAPTER: usize = 1572; // sizeof(AdapterInfo)
const ADAPTER_INDEX: usize = 4;
const ADAPTER_DISPLAY_NAME: usize = 536;
const ADAPTER_PRESENT: usize = 792;
const DISPLAY: usize = 552; // sizeof(ADLDisplayInfo)
const DISPLAY_VALUE: usize = 548;
const CONNECTED_AND_MAPPED: i32 = 3;

/// ADLDisplayEDIDData.
#[repr(C)]
struct Edid {
    size: i32,
    flag: i32,
    edid_size: i32,
    block: i32,
    data: [u8; 256],
    reserved: [i32; 4],
}
const _: () = assert!(size_of::<Edid>() == 288);

#[link(name = "msvcrt")]
extern "C" {
    fn malloc(n: usize) -> Ptr;
    fn free(p: Ptr);
}
unsafe extern "system" fn allocate(n: i32) -> Ptr {
    malloc(n.max(0) as usize)
}

type Exchange = unsafe extern "C" fn(i32, i32, i32, i32, i32, *mut u8, *mut i32, *mut u8) -> i32;

struct Api {
    count: unsafe extern "C" fn(*mut i32) -> i32,
    adapters: unsafe extern "C" fn(*mut u8, i32) -> i32,
    displays: unsafe extern "C" fn(i32, *mut i32, *mut *mut u8, i32) -> i32,
    edid: unsafe extern "C" fn(i32, i32, *mut Edid) -> i32,
    exchange: Exchange,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let lib = Library::open("atiadlxx.dll")?;
        let start: unsafe extern "C" fn(unsafe extern "system" fn(i32) -> Ptr, i32) -> i32 = lib.get(c"ADL_Main_Control_Create")?;
        if start(allocate, 1) < 0 {
            return None;
        }
        Some(Api {
            count: lib.get(c"ADL_Adapter_NumberOfAdapters_Get")?,
            adapters: lib.get(c"ADL_Adapter_AdapterInfo_Get")?,
            displays: lib.get(c"ADL_Display_DisplayInfo_Get")?,
            edid: lib.get(c"ADL_Display_EdidData_Get")?,
            exchange: lib.get(c"ADL_Display_DDCBlockAccess_Get")?,
        })
    })
    .as_ref()
}

fn int(b: &[u8], at: usize) -> i32 {
    b.get(at..at + 4).map_or(0, |b| i32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
}

fn name(adapter: &[u8]) -> &[u8] {
    let b = &adapter[ADAPTER_DISPLAY_NAME..ADAPTER_PRESENT];
    &b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]
}

pub fn find(screens: &[Screen]) -> Vec<Port> {
    let mut ports = Vec::new();
    let Some(api) = api() else { return ports };
    let mut n = 0;
    if unsafe { (api.count)(&mut n) } != 0 || !(1..=256).contains(&n) {
        return ports;
    }
    let mut adapters = vec![0u8; ADAPTER * n as usize];
    if unsafe { (api.adapters)(adapters.as_mut_ptr(), adapters.len() as i32) } != 0 {
        return ports;
    }
    // ADL lists one adapter per Windows display.
    for a in adapters.chunks_exact(ADAPTER).filter(|a| int(a, ADAPTER_PRESENT) != 0) {
        let Some(screen) = screens.iter().find(|s| s.name.as_bytes() == name(a)) else { continue };
        let adapter = int(a, ADAPTER_INDEX);
        for display in displays(api, adapter) {
            let mut e = Edid { size: 288, flag: 0, edid_size: 0, block: 0, data: [0; 256], reserved: [0; 4] };
            if unsafe { (api.edid)(adapter, display, &mut e) } != 0 {
                continue;
            }
            if let Some(product) = edid_product(&e.data) {
                let link = Box::new(Amd { exchange: api.exchange, adapter, display });
                ports.push(Port { key: screen.key, product, gpu: "AMD", place: [2, adapter as usize, display as usize], link });
            }
        }
    }
    ports
}

/// Logical indices of the displays that show this adapter's desktop.
fn displays(api: &Api, adapter: i32) -> Vec<i32> {
    let (mut n, mut list) = (0, null_mut());
    if unsafe { (api.displays)(adapter, &mut n, &mut list, 0) } != 0 || list.is_null() {
        return vec![];
    }
    let bytes = unsafe { std::slice::from_raw_parts(list, DISPLAY * n.max(0) as usize) };
    let found = bytes.chunks_exact(DISPLAY)
        .filter(|d| int(d, DISPLAY_VALUE) & CONNECTED_AND_MAPPED == CONNECTED_AND_MAPPED && int(d, 8) == adapter)
        .map(|d| int(d, 0))
        .collect();
    unsafe { free(list.cast()) };
    found
}

struct Amd {
    exchange: Exchange,
    adapter: i32,
    display: i32,
}

impl Link for Amd {
    fn send(&mut self, message: &[u8]) -> bool {
        let (mut m, mut none) = (message.to_vec(), 0);
        unsafe { (self.exchange)(self.adapter, self.display, 0, 0, m.len() as i32, m.as_mut_ptr(), &mut none, null_mut()) == 0 }
    }
    fn receive(&mut self, buffer: &mut [u8]) -> bool {
        buffer.fill(0);
        let (mut ask, mut n) = ([0x6Fu8], buffer.len() as i32);
        unsafe { (self.exchange)(self.adapter, self.display, 0, 0, 1, ask.as_mut_ptr(), &mut n, buffer.as_mut_ptr()) == 0 }
    }
}
