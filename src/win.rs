//! Windows: NVAPI (access to the video cable), HDR state, locking between programs.
use crate::lang::tr;
use crate::ddc;
use crate::engine::{Bus, Handoff};
use std::ffi::{c_char, c_void};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

type Ptr = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: Ptr, flags: u32) -> Ptr;
    fn GetProcAddress(lib: Ptr, name: *const c_char) -> Ptr;
    fn CreateMutexW(sa: Ptr, own: i32, name: *const u16) -> Ptr;
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> Ptr;
    fn WaitForSingleObject(h: Ptr, ms: u32) -> u32;
    fn ReleaseMutex(h: Ptr) -> i32;
    fn CloseHandle(h: Ptr) -> i32;
    fn GetTickCount64() -> u64;
    fn AttachConsole(pid: u32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn GetDisplayConfigBufferSizes(flags: u32, paths: *mut u32, modes: *mut u32) -> i32;
    fn QueryDisplayConfig(flags: u32, np: *mut u32, p: Ptr, nm: *mut u32, m: Ptr, topo: Ptr) -> i32;
    fn DisplayConfigGetDeviceInfo(p: Ptr) -> i32;
    fn DisplayConfigSetDeviceInfo(p: Ptr) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn attach_console() {
    unsafe { AttachConsole(u32::MAX) };
}

// ---------------------------------------------------------------- NVAPI

#[repr(C)]
struct I2cInfo {
    version: u32,
    display_mask: u32,
    is_ddc: u8,
    dev_addr: u8,
    reg_addr: *mut u8,
    reg_size: u32,
    data: *mut u8,
    size: u32,
    speed: u32,
    speed_khz: u32,
    port: u8,
    port_set: u32,
}
#[repr(C)]
struct Edid {
    version: u32,
    data: [u8; 256],
    size: u32,
    id: u32,
    offset: u32,
}
const _: () = assert!(size_of::<I2cInfo>() == 64 && size_of::<Edid>() == 272);

type I2cFn = unsafe extern "C" fn(Ptr, *mut I2cInfo) -> i32;

/// NVAPI functions. Loaded once and never unloaded.
struct Api {
    gpus: unsafe extern "C" fn(*mut Ptr, *mut i32) -> i32,
    outputs: unsafe extern "C" fn(Ptr, *mut u32) -> i32,
    edid: unsafe extern "C" fn(Ptr, u32, *mut Edid) -> i32,
    read: I2cFn,
    write: I2cFn,
    id_of_output: unsafe extern "C" fn(Ptr, u32, *mut u32) -> i32,
    id_of_name: unsafe extern "C" fn(*const c_char, *mut u32) -> i32,
}

fn api() -> Result<&'static Api, String> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let lib = LoadLibraryExW(wide("nvapi64.dll").as_ptr(), std::ptr::null_mut(), 0x800);
        if lib.is_null() {
            return Err(tr("NVIDIA driver not found.", "No se encontró el controlador de NVIDIA.").into());
        }
        let q = GetProcAddress(lib, c"nvapi_QueryInterface".as_ptr());
        if q.is_null() {
            return Err(tr("The NVIDIA driver is not supported.", "El controlador de NVIDIA no es compatible.").into());
        }
        let q: unsafe extern "C" fn(u32) -> Ptr = std::mem::transmute(q);
        let get = |id: u32| {
            let p = q(id);
            if p.is_null() { Err(tr("The NVIDIA driver does not offer DDC access.", "El controlador de NVIDIA no ofrece acceso DDC.").to_string()) } else { Ok(p) }
        };
        let init: unsafe extern "C" fn() -> i32 = std::mem::transmute(get(0x0150_E828)?);
        if init() != 0 {
            return Err(tr("NVAPI could not be started.", "No se pudo iniciar NVAPI.").into());
        }
        Ok(Api {
            gpus: std::mem::transmute(get(0xE5AC_921F)?),
            outputs: std::mem::transmute(get(0xE3E8_9B6F)?),
            edid: std::mem::transmute(get(0x37D3_2E69)?),
            read: std::mem::transmute(get(0x2FDE_12C5)?),
            write: std::mem::transmute(get(0xE812_EB07)?),
            id_of_output: std::mem::transmute(get(0x08F2_BAB4)?),
            id_of_name: std::mem::transmute(get(0xAE45_7190)?),
        })
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// DDC connection to one specific Xiaomi.
pub struct Nvidia {
    /// NVIDIA's identifier for the display; tells identical monitors apart.
    pub key: u32,
    gpu: Ptr,
    mask: u32,
    read: I2cFn,
    write: I2cFn,
    addr: Option<u8>,
}

impl Nvidia {
    pub fn same_port(&self, o: &Self) -> bool {
        (self.key, self.gpu, self.mask) == (o.key, o.gpu, o.mask)
    }

    /// Every connected Xiaomi, from left to right. Never talks to other monitors.
    pub fn all() -> Result<Vec<Self>, String> {
        let api = api()?;
        let mut found = Vec::new();
        unsafe {
            let (mut list, mut n) = ([std::ptr::null_mut(); 64], 0);
            if (api.gpus)(list.as_mut_ptr(), &mut n) != 0 {
                return Err(tr("No NVIDIA graphics card found.", "No se encontró una tarjeta NVIDIA.").into());
            }
            for &gpu in &list[..n.clamp(0, 64) as usize] {
                let mut active = 0;
                if (api.outputs)(gpu, &mut active) != 0 {
                    continue;
                }
                for mask in (0..32).map(|b| 1u32 << b).filter(|m| active & m != 0) {
                    let mut e = Edid { version: 3 << 16 | 272, data: [0; 256], size: 0, id: 0, offset: 0 };
                    if (api.edid)(gpu, mask, &mut e) == 0
                        && e.data[..12] == [0, 255, 255, 255, 255, 255, 255, 0, 0x61, 0xA9, 0xB2, 0x27]
                    {
                        let mut key = 0;
                        if (api.id_of_output)(gpu, mask, &mut key) != 0 || key == 0 {
                            key = mask; // no identifier: good enough to tell them apart in this session
                        }
                        found.push(Nvidia { key, gpu, mask, read: api.read, write: api.write, addr: None });
                    }
                }
            }
        }
        if found.is_empty() {
            return Err(tr("Xiaomi G Pro 27i not found. Check that it is on and connected to the NVIDIA card.", "No se encontró el Xiaomi G Pro 27i. Revisa que esté encendido y conectado a la tarjeta NVIDIA.").into());
        }
        let screens = screens();
        found.sort_by_key(|m| screens.iter().find(|s| s.key == m.key).map_or(i32::MAX, |s| s.x));
        Ok(found)
    }

    fn info(&self, addr: u8, data: &mut [u8]) -> I2cInfo {
        I2cInfo {
            version: 3 << 16 | 64,
            display_mask: self.mask,
            is_ddc: 1,
            dev_addr: addr,
            reg_addr: std::ptr::null_mut(),
            reg_size: 0,
            data: data.as_mut_ptr(),
            size: data.len() as u32,
            speed: 0xFFFF,
            speed_khz: 0,
            port: 0,
            port_set: 0,
        }
    }
}

impl Bus for Nvidia {
    fn write(&mut self, payload: &[u8]) -> bool {
        let mut f = ddc::frame(payload);
        let mut reg = f[1];
        let mut i = self.info(0x6E, &mut f[2..]);
        i.reg_addr = &mut reg;
        i.reg_size = 1;
        unsafe { (self.write)(self.gpu, &mut i) == 0 }
    }

    fn read(&mut self, buf: &mut [u8]) -> bool {
        if let Some(a) = self.addr {
            buf.fill(0);
            let mut i = self.info(a, buf);
            return unsafe { (self.read)(self.gpu, &mut i) == 0 };
        }
        // Depending on the driver, the read address is 6F or 6E: the first valid reply settles it.
        let mut any = false;
        for a in [0x6F, 0x6E] {
            let mut t = vec![0; buf.len()];
            let mut i = self.info(a, &mut t);
            if unsafe { (self.read)(self.gpu, &mut i) } == 0 {
                let good = ddc::reply(&t).is_some();
                if good || !any {
                    buf.copy_from_slice(&t);
                }
                any = true;
                if good {
                    self.addr = Some(a);
                    break;
                }
            }
        }
        any
    }
}

// ---------------------------------------------------------------- Lock shared with xiaomi-ld

pub struct BusLock(Ptr);

impl BusLock {
    pub fn acquire() -> Result<Self, String> {
        let name = wide(r"Local\XiaomiGPro27iDdcBusLock_v2");
        unsafe {
            let mut h = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
            if h.is_null() {
                h = OpenMutexW(0x0010_0001, 0, name.as_ptr());
            }
            if h.is_null() {
                return Err(tr("Access to the monitor could not be reserved.", "No se pudo reservar el acceso al monitor.").into());
            }
            match WaitForSingleObject(h, 10_000) {
                0 | 0x80 => Ok(BusLock(h)),
                _ => {
                    CloseHandle(h);
                    Err(tr("Another program is using the monitor. Try again.", "Otro programa está usando el monitor. Inténtalo de nuevo.").into())
                }
            }
        }
    }
}
impl Drop for BusLock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

/// With a single Xiaomi it uses the same file as xiaomi-ld, so both programs agree.
/// With several, each monitor has its own.
pub struct HandoffFile {
    pub key: u32,
    pub only: bool,
}

impl HandoffFile {
    fn path(name: &str) -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join("XiaomiDimming").join(name))
    }
    fn names(&self) -> Vec<String> {
        let own = format!("pwm_handoff-{:08x}.flag", self.key);
        if self.only { vec!["pwm_handoff.flag".into(), own] } else { vec![own] }
    }
    /// Windows boot time in .NET ticks (100 ns since year 1).
    fn boot() -> i64 {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| (d.as_nanos() / 100) as i64).unwrap_or(0);
        621_355_968_000_000_000 + now - unsafe { GetTickCount64() } as i64 * 10_000
    }
}
impl Handoff for HandoffFile {
    fn active(&self) -> bool {
        Self::path(&self.names()[0])
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| s.trim().parse::<i64>().ok())
            .is_some_and(|t| (Self::boot() - t).abs() <= 150_000_000)
    }
    fn set(&mut self, on: bool) {
        for p in self.names().iter().filter_map(|n| Self::path(n)) {
            if on {
                let _ = p.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(p, Self::boot().to_string());
            } else {
                let _ = std::fs::remove_file(p);
            }
        }
    }
}

// ---------------------------------------------------------------- Windows displays and HDR

/// A Xiaomi as Windows sees it.
#[derive(Clone, Debug)]
pub struct Screen {
    pub key: u32,
    x: i32,
    pub hdr: bool,
    pub hdr_supported: bool,
    target: [u32; 3],
}

fn ask(kind: u32, size: usize, target: [u32; 3]) -> Option<Vec<u32>> {
    let mut b = vec![0u32; size / 4];
    b[0] = kind;
    b[1] = size as u32;
    b[2..5].copy_from_slice(&target);
    (unsafe { DisplayConfigGetDeviceInfo(b.as_mut_ptr().cast()) } == 0).then_some(b)
}

pub fn screens() -> Vec<Screen> {
    const PATH: usize = 72 / 4;
    const MODE: usize = 64 / 4;
    let (mut np, mut nm) = (0, 0);
    // u64 for alignment
    let (mut paths, mut modes);
    unsafe {
        if GetDisplayConfigBufferSizes(2, &mut np, &mut nm) != 0 {
            return vec![];
        }
        paths = vec![0u64; np as usize * PATH / 2];
        modes = vec![0u64; nm as usize * MODE / 2];
        if QueryDisplayConfig(2, &mut np, paths.as_mut_ptr().cast(), &mut nm, modes.as_mut_ptr().cast(), std::ptr::null_mut()) != 0 {
            return vec![];
        }
    }
    let words = |v: &[u64]| v.iter().flat_map(|q| [*q as u32, (*q >> 32) as u32]).collect::<Vec<u32>>();
    let (paths, modes) = (words(&paths), words(&modes));
    let mut out = Vec::new();
    for p in paths.chunks_exact(PATH).take(np as usize) {
        let target = [p[5], p[6], p[7]];
        if !ask(2, 420, target).is_some_and(|b| matches!(b[7], 0x27B2_A961 | 0x27B2_61A9)) {
            continue;
        }
        let (hdr, hdr_supported) = match ask(15, 36, target) {
            Some(b) => (b[8] == 2, b[5] & 0x10 != 0),
            None => ask(9, 32, target).map_or((false, false), |b| (b[5] & 6 == 2, b[5] & 1 != 0)),
        };
        // \\.\DISPLAYn -> NVIDIA identifier
        let mut key = 0;
        if let (Some(b), Ok(api)) = (ask(1, 84, [p[0], p[1], p[2]]), api()) {
            let mut name: Vec<u8> = b[5..].iter().flat_map(|w| [*w as u8, (*w >> 16) as u8]).take_while(|c| *c != 0).collect();
            name.push(0);
            unsafe { (api.id_of_name)(name.as_ptr().cast(), &mut key) };
        }
        let x = modes.get(p[3] as usize * MODE + 7).map_or(0, |x| *x as i32);
        out.push(Screen { key, x, hdr, hdr_supported, target });
    }
    out
}

pub fn screen(key: u32) -> Option<Screen> {
    let mut all = screens();
    if let Some(i) = all.iter().position(|s| s.key == key) {
        return Some(all.swap_remove(i));
    }
    // With a single Xiaomi there is no ambiguity, even if the identifiers do not match.
    if all.len() == 1 { all.pop() } else { None }
}

/// Same as the HDR switch in Windows Settings, only for this monitor.
pub fn set_hdr(key: u32, on: bool) -> Result<(), String> {
    let s = screen(key).ok_or(tr("Windows does not list this monitor as an active display.", "Windows no muestra este monitor como pantalla activa."))?;
    if s.hdr == on {
        return Ok(());
    }
    if on && !s.hdr_supported {
        return Err(tr("Windows does not offer HDR on this monitor. Turn HDR on in the monitor's menu.", "Windows no ofrece HDR en este monitor. Activa HDR en el menú del monitor.").into());
    }
    // 16: Windows 11 24H2 or later; 10: earlier versions.
    let ok = [16, 10].iter().any(|kind| {
        let mut b = [*kind, 24, s.target[0], s.target[1], s.target[2], on as u32];
        unsafe { DisplayConfigSetDeviceInfo(b.as_mut_ptr().cast()) == 0 }
    });
    for _ in 0..30 {
        if ok && screen(key).is_some_and(|s| s.hdr == on) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err(if on {
        tr("Windows could not turn HDR on.", "Windows no pudo activar HDR.")
    } else {
        tr("Windows could not turn HDR off.", "Windows no pudo desactivar HDR.")
    }
    .into())
}
