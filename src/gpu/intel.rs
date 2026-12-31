//! Intel: Graphics Control Library, written from Intel's public header and I2C sample.
//! Not tested on Intel hardware.
use super::{Library, Port, Ptr};
use crate::display::Screen;
use crate::lang::tr;
use crate::monitor::Link;
use crate::protocol::edid_product;
use std::ptr::null_mut;
use std::sync::OnceLock;

/// ctl_init_args_t.
#[repr(C)]
struct Init {
    size: u32,
    version: u8,
    app_version: u32,
    flags: u32,
    supported: u32,
    app_id: [u32; 4],
}
/// ctl_i2c_access_args_t.
#[repr(C)]
struct Transfer {
    size: u32,
    version: u8,
    data_size: u32,
    address: u32,
    operation: u32,
    offset: u32,
    flags: u32,
    rad: u64,
    data: [u8; 128],
}
/// ctl_edid_management_args_t.
#[repr(C)]
struct Edid {
    size: u32,
    version: u8,
    operation: u32,
    kind: u32,
    edid_size: u32,
    buffer: *mut u8,
    flags: u32,
}
/// Start of ctl_display_properties_t; the rest is not used.
#[repr(C, align(8))]
struct Properties {
    size: u32,
    version: u8,
    target: u32,
    rest: [u32; 47],
}
const _: () = assert!(size_of::<Init>() == 36 && size_of::<Transfer>() == 168 && size_of::<Edid>() == 40 && size_of::<Properties>() == 200);

const READ: u32 = 1;
const WRITE: u32 = 2;
const NEEDS_ADMIN: u32 = 0x4000_0006;

type List = unsafe extern "C" fn(Ptr, *mut u32, *mut Ptr) -> u32;
type Access = unsafe extern "C" fn(Ptr, *mut Transfer) -> u32;

struct Api {
    session: usize,
    devices: List,
    outputs: List,
    properties: unsafe extern "C" fn(Ptr, *mut Properties) -> u32,
    edid: unsafe extern "C" fn(Ptr, *mut Edid) -> u32,
    access: Access,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let lib = Library::open("ControlLib.dll")?;
        let start: unsafe extern "C" fn(*mut Init, *mut Ptr) -> u32 = lib.get(c"ctlInit")?;
        let mut init = Init { size: 36, version: 0, app_version: 1 << 16 | 1, flags: 0, supported: 0, app_id: [0; 4] };
        let mut session = null_mut();
        if start(&mut init, &mut session) != 0 {
            return None;
        }
        Some(Api {
            session: session as usize,
            devices: lib.get(c"ctlEnumerateDevices")?,
            outputs: lib.get(c"ctlEnumerateDisplayOutputs")?,
            properties: lib.get(c"ctlGetDisplayProperties")?,
            edid: lib.get(c"ctlEdidManagement")?,
            access: lib.get(c"ctlI2CAccess")?,
        })
    })
    .as_ref()
}

/// Intel's lists are asked for twice: first the length, then the content.
fn list(f: List, of: Ptr) -> Vec<Ptr> {
    let mut n = 0;
    if unsafe { f(of, &mut n, null_mut()) } != 0 || n > 256 {
        return vec![];
    }
    let mut all = vec![null_mut(); n as usize];
    if n == 0 || unsafe { f(of, &mut n, all.as_mut_ptr()) } != 0 {
        return vec![];
    }
    all.truncate(n as usize);
    all
}

fn edid(api: &Api, output: Ptr) -> Option<Vec<u8>> {
    let mut e = Edid { size: 40, version: 0, operation: 1, kind: 3, edid_size: 0, buffer: null_mut(), flags: 0 };
    if unsafe { (api.edid)(output, &mut e) } != 0 || !(128..=4096).contains(&e.edid_size) {
        return None;
    }
    let mut data = vec![0; e.edid_size as usize];
    e.buffer = data.as_mut_ptr();
    (unsafe { (api.edid)(output, &mut e) } == 0).then_some(data)
}

pub fn find(screens: &[Screen]) -> Vec<Port> {
    let mut ports = Vec::new();
    let Some(api) = api() else { return ports };
    for device in list(api.devices, api.session as Ptr) {
        for output in list(api.outputs, device) {
            let mut p = Properties { size: 200, version: 0, target: 0, rest: [0; 47] };
            if unsafe { (api.properties)(output, &mut p) } != 0 {
                continue;
            }
            let Some(screen) = screens.iter().find(|s| s.target[2] == p.target) else { continue };
            if let Some(product) = edid(api, output).and_then(|e| edid_product(&e)) {
                let link = Box::new(Intel { access: api.access, output, needs_admin: false });
                ports.push(Port { key: screen.key, product, gpu: "Intel", place: [3, p.target as usize, 0], link });
            }
        }
    }
    ports
}

struct Intel {
    access: Access,
    output: Ptr,
    needs_admin: bool,
}

impl Intel {
    fn run(&mut self, operation: u32, data: &mut [u8]) -> bool {
        let mut t = Transfer { size: 168, version: 0, data_size: data.len() as u32, address: 0x6E, operation, offset: 0x51, flags: 0, rad: 0, data: [0; 128] };
        if data.len() > t.data.len() {
            return false;
        }
        t.data[..data.len()].copy_from_slice(data);
        let result = unsafe { (self.access)(self.output, &mut t) };
        self.needs_admin = result == NEEDS_ADMIN;
        data.copy_from_slice(&t.data[..data.len()]);
        result == 0
    }
}

impl Link for Intel {
    fn send(&mut self, message: &[u8]) -> bool {
        self.run(WRITE, &mut message[2..].to_vec()) // address and sender go in their own fields
    }
    fn receive(&mut self, buffer: &mut [u8]) -> bool {
        buffer.fill(0);
        self.run(READ, buffer)
    }
    fn reason(&self) -> Option<&'static str> {
        self.needs_admin.then(|| tr(
            "The Intel driver requires administrator rights: run this program as administrator.",
            "El controlador de Intel exige permisos de administrador: ejecuta este programa como administrador.",
        ))
    }
}
