//! What the program needs from macOS: the I2C channel of the Apple Silicon display driver and the
//! HDR switch. Apple does not document either, so everything is looked up at run time.
use crate::fail::{fail, Res, NOT_FOUND};
use crate::lang::tr;
use crate::monitor::Link;
use crate::protocol::edid_product;
pub use crate::unix::*;
use std::ffi::{c_char, c_void, CStr, CString};
use std::time::{Duration, Instant};

type Ref = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(r: Ref);
    fn CFGetTypeID(r: Ref) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFStringCreateWithCString(alloc: Ref, text: *const c_char, encoding: u32) -> Ref;
    fn CFStringGetCString(s: Ref, out: *mut c_char, size: isize, encoding: u32) -> u8;
    fn CFDataGetBytePtr(d: Ref) -> *const u8;
    fn CFDataGetLength(d: Ref) -> isize;
}
#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> Ref;
    fn IOServiceGetMatchingServices(port: u32, matching: Ref, found: *mut u32) -> i32;
    fn IOIteratorNext(i: u32) -> u32;
    fn IOObjectRelease(o: u32) -> i32;
    fn IORegistryEntryCreateCFProperty(e: u32, key: Ref, alloc: Ref, options: u32) -> Ref;
}
#[repr(C)]
#[derive(Default)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetOnlineDisplayList(max: u32, list: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayVendorNumber(d: u32) -> u32;
    fn CGDisplayModelNumber(d: u32) -> u32;
    fn CGDisplaySerialNumber(d: u32) -> u32;
    fn CGDisplayBounds(d: u32) -> Rect;
    fn CGDisplayCopyDisplayMode(d: u32) -> Ref;
    fn CGDisplayModeGetRefreshRate(m: Ref) -> f64;
    fn CGDisplayModeRelease(m: Ref);
}
extern "C" {
    fn dlopen(path: *const c_char, mode: i32) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    fn sysctlbyname(name: *const c_char, out: *mut c_void, size: *mut usize, new: Ref, new_size: usize) -> i32;
}

const UTF8: u32 = 0x0800_0100;
const DDC: u32 = 0x37;

/// A private function, or `None` if this macOS no longer has it.
fn private<T: Copy>(library: &CStr, name: &CStr) -> Option<T> {
    assert_eq!(size_of::<T>(), size_of::<Ref>());
    unsafe {
        let p = dlsym(dlopen(library.as_ptr(), 1), name.as_ptr());
        (!p.is_null()).then(|| std::mem::transmute_copy(&p))
    }
}

/// A reference that is released on its own.
struct Owned(Ref);

impl Owned {
    fn new(r: Ref) -> Option<Self> {
        (!r.is_null()).then_some(Owned(r))
    }
    fn text(s: &CStr) -> Option<Self> {
        Self::new(unsafe { CFStringCreateWithCString(std::ptr::null(), s.as_ptr(), UTF8) })
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

type Transfer = unsafe extern "C" fn(Ref, u32, u32, *mut u8, u32) -> i32;

#[derive(Clone, Copy)]
struct Calls {
    create: unsafe extern "C" fn(Ref, u32) -> Ref,
    edid: unsafe extern "C" fn(Ref, *mut Ref) -> i32,
    write: Transfer,
    read: Transfer,
}

fn calls() -> Option<Calls> {
    let io = c"/System/Library/Frameworks/IOKit.framework/IOKit";
    Some(Calls {
        create: private(io, c"IOAVServiceCreateWithService")?,
        edid: private(io, c"IOAVServiceCopyEDID")?,
        write: private(io, c"IOAVServiceWriteI2C")?,
        read: private(io, c"IOAVServiceReadI2C")?,
    })
}

struct Channel {
    service: Owned,
    calls: Calls,
    frame: Duration,
}

impl Channel {
    fn write(&self, message: &[u8]) -> bool {
        // The driver adds the monitor's address and takes ours apart.
        let mut body = message[2..].to_vec();
        unsafe { (self.calls.write)(self.service.0, DDC, message[1] as u32, body.as_mut_ptr(), body.len() as u32) == 0 }
    }
}

impl Link for Channel {
    /// The monitor misses messages that arrive at a certain point of each video frame: sent at any
    /// time, only one in three gets an answer. The driver finishes sending in step with the frames,
    /// so the first copy sets the beat and the second goes half a frame later, away from that point:
    /// three in four. Every message we use means the same once or twice.
    fn send(&mut self, message: &[u8]) -> bool {
        if !self.write(message) {
            return false;
        }
        // Sleeping is not precise enough.
        let second = Instant::now() + self.frame / 2;
        while Instant::now() < second {
            std::hint::spin_loop();
        }
        self.write(message)
    }
    fn receive(&mut self, buffer: &mut [u8]) -> bool {
        buffer.fill(0);
        unsafe { (self.calls.read)(self.service.0, DDC, 0x51, buffer.as_mut_ptr(), buffer.len() as u32) == 0 }
    }
}

/// The external outputs of the display driver.
fn channels(calls: Calls) -> Vec<Channel> {
    let mut found = Vec::new();
    let (Some(location), mut list) = (Owned::text(c"Location"), 0) else { return found };
    unsafe {
        if IOServiceGetMatchingServices(0, IOServiceMatching(c"DCPAVServiceProxy".as_ptr()), &mut list) != 0 {
            return found;
        }
        loop {
            let entry = IOIteratorNext(list);
            if entry == 0 {
                break;
            }
            let place = Owned::new(IORegistryEntryCreateCFProperty(entry, location.0, std::ptr::null(), 0));
            let external = place.is_some_and(|p| {
                let mut text = [0 as c_char; 32];
                CFGetTypeID(p.0) == CFStringGetTypeID() && CFStringGetCString(p.0, text.as_mut_ptr(), 32, UTF8) != 0 && CStr::from_ptr(text.as_ptr()) == c"External"
            });
            if external {
                if let Some(service) = Owned::new((calls.create)(std::ptr::null(), entry)) {
                    found.push(Channel { service, calls, frame: Duration::from_millis(16) });
                }
            }
            IOObjectRelease(entry);
        }
        IOObjectRelease(list);
    }
    found
}

impl Channel {
    fn edid(&self) -> Option<Vec<u8>> {
        let mut data = std::ptr::null();
        unsafe {
            (self.calls.edid)(self.service.0, &mut data);
            let data = Owned::new(data)?;
            Some(std::slice::from_raw_parts(CFDataGetBytePtr(data.0), CFDataGetLength(data.0) as usize).to_vec())
        }
    }
}

struct Screen {
    id: u32,
    /// Maker, product and serial number, as in the EDID.
    who: (u32, u32, u32),
    x: i32,
}

fn screens() -> Vec<Screen> {
    let (mut ids, mut n) = ([0; 16], 0);
    unsafe {
        CGGetOnlineDisplayList(16, ids.as_mut_ptr(), &mut n);
        ids[..n as usize].iter().map(|&id| Screen {
            id,
            who: (CGDisplayVendorNumber(id), CGDisplayModelNumber(id), CGDisplaySerialNumber(id)),
            x: CGDisplayBounds(id).x as i32,
        }).collect()
    }
}

/// How long the screen shows each frame.
fn frame(id: u32) -> Duration {
    let hz = unsafe {
        let mode = CGDisplayCopyDisplayMode(id);
        if mode.is_null() {
            return Duration::from_millis(16);
        }
        let hz = CGDisplayModeGetRefreshRate(mode);
        CGDisplayModeRelease(mode);
        hz
    };
    Duration::from_secs_f64(1.0 / if hz >= 24.0 { hz } else { 60.0 })
}

pub fn ports() -> Res<Vec<Port>> {
    #[cfg(feature = "demo")]
    if let Ok(n) = std::env::var("CONTROL_XIAOMI_DEMO") {
        return demo(n.parse().unwrap_or(1));
    }
    let Some(calls) = calls() else {
        return fail(NOT_FOUND, tr("This Mac cannot talk to the monitor: it needs Apple Silicon.", "Este Mac no puede comunicarse con el monitor: necesita Apple Silicon."));
    };
    let mut screens = screens();
    let mut ports = Vec::new();
    for (i, mut c) in channels(calls).into_iter().enumerate() {
        let Some(edid) = c.edid().filter(|e| e.len() >= 128) else { continue };
        let Some(product) = edid_product(&edid) else { continue };
        let who = (u16::from_be_bytes([edid[8], edid[9]]) as u32, product as u32, u32::from_le_bytes([edid[12], edid[13], edid[14], edid[15]]));
        // Two equal monitors with the same serial number are told apart by their order.
        let at = screens.iter().position(|s| s.who == who).or_else(|| screens.iter().position(|s| (s.who.0, s.who.1) == (who.0, who.1)));
        c.frame = at.map_or(c.frame, |n| frame(screens[n].id));
        // Without a screen, the monitor is showing another input.
        let (key, x) = at.map(|n| screens.remove(n)).map_or((0x8000_0000 + i as u32, i32::MAX), |s| (s.id, s.x));
        ports.push((x, Port { key, product, gpu: "Apple Silicon", place: [i, key as usize, 0], link: Box::new(c) }));
    }
    if ports.is_empty() {
        return fail(NOT_FOUND, tr("Xiaomi G Pro 27i not found. Check that it is on and connected to this Mac.", "No se encontró el Xiaomi G Pro 27i. Revisa que esté encendido y conectado a este Mac."));
    }
    ports.sort_by_key(|p| p.0);
    Ok(ports.into_iter().map(|p| p.1).collect())
}

const SKYLIGHT: &CStr = c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight";

/// What macOS says, unless `--hdr` already did.
/// One bit for each simulated monitor.
#[cfg(feature = "demo")]
static DEMO_HDR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn is_hdr(key: u32) -> Option<bool> {
    #[cfg(feature = "demo")]
    if std::env::var_os("CONTROL_XIAOMI_DEMO").is_some() {
        return Some(DEMO_HDR.load(std::sync::atomic::Ordering::SeqCst) >> (key & 31) & 1 == 1);
    }
    known_hdr().or_else(|| {
        let on: unsafe extern "C" fn(u32) -> bool = private(SKYLIGHT, c"SLSDisplayIsHDRModeEnabled")?;
        screens().iter().any(|s| s.id == key).then(|| unsafe { on(key) })
    })
}

pub fn set_hdr(key: u32, on: bool) -> Res<()> {
    #[cfg(feature = "demo")]
    if std::env::var_os("CONTROL_XIAOMI_DEMO").is_some() {
        let bit = 1 << (key & 31);
        if on { DEMO_HDR.fetch_or(bit, std::sync::atomic::Ordering::SeqCst) } else { DEMO_HDR.fetch_and(!bit, std::sync::atomic::Ordering::SeqCst) };
        return Ok(());
    }
    let set: Option<unsafe extern "C" fn(u32, bool, i32, i32) -> i32> = private(SKYLIGHT, c"SLSDisplaySetHDRModeEnabled");
    if let Some(set) = set.filter(|_| screens().iter().any(|s| s.id == key)) {
        unsafe { set(key, on, 0, 0) };
        // It takes a moment, and its return value says nothing useful.
        for _ in 0..20 {
            if is_hdr(key) == Some(on) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    fail(1, tr("macOS did not change HDR. Try it in System Settings, Displays.", "macOS no cambió el HDR. Prueba en Ajustes del Sistema, Pantallas."))
}

fn sysctl(name: &str) -> String {
    let (mut out, mut size) = ([0u8; 64], 64);
    let name = CString::new(name).unwrap_or_default();
    unsafe { sysctlbyname(name.as_ptr(), out.as_mut_ptr().cast(), &mut size, std::ptr::null(), 0) };
    String::from_utf8_lossy(&out).trim_end_matches('\0').into()
}

pub fn system() -> String {
    format!("macOS {}, {}", sysctl("kern.osproductversion"), sysctl("machdep.cpu.brand_string"))
}

/// The language macOS shows its interface in.
pub fn language() -> Option<String> {
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFLocaleCopyPreferredLanguages() -> Ref;
        fn CFArrayGetCount(a: Ref) -> isize;
        fn CFArrayGetValueAtIndex(a: Ref, i: isize) -> Ref;
    }
    unsafe {
        let list = Owned::new(CFLocaleCopyPreferredLanguages())?;
        let mut text = [0 as c_char; 32];
        let ok = CFArrayGetCount(list.0) > 0 && CFStringGetCString(CFArrayGetValueAtIndex(list.0, 0), text.as_mut_ptr(), 32, UTF8) != 0;
        ok.then(|| CStr::from_ptr(text.as_ptr()).to_string_lossy().into())
    }
}
