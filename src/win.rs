//! What the program needs from Windows, apart from the interface.
use crate::display;
use crate::fail::{fail, Res};
use crate::gpu::{self, Port};
use crate::lang::tr;
use crate::monitor::Memory;
use crate::shell;
use std::ffi::c_void;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub use display::set_hdr;

type Ptr = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(sa: Ptr, own: i32, name: *const u16) -> Ptr;
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> Ptr;
    fn WaitForSingleObject(h: Ptr, ms: u32) -> u32;
    fn ReleaseMutex(h: Ptr) -> i32;
    fn CloseHandle(h: Ptr) -> i32;
    fn GetTickCount64() -> u64;
    fn AttachConsole(pid: u32) -> i32;
    fn GlobalAlloc(flags: u32, n: usize) -> Ptr;
    fn GlobalLock(h: Ptr) -> Ptr;
    fn GlobalUnlock(h: Ptr) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn OpenClipboard(h: Ptr) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, h: Ptr) -> Ptr;
    fn CloseClipboard() -> i32;
}
#[link(name = "ntdll")]
extern "system" {
    fn RtlGetVersion(v: *mut u32) -> i32;
}
#[link(name = "powrprof", kind = "raw-dylib")]
extern "system" {
    fn PowerSettingRegisterNotification(setting: *const Guid, flags: u32, to: *const Subscription, handle: *mut Ptr) -> u32;
}
#[link(name = "winhttp", kind = "raw-dylib")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> Ptr;
    fn WinHttpSetTimeouts(h: Ptr, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpConnect(h: Ptr, server: *const u16, port: u16, zero: u32) -> Ptr;
    fn WinHttpOpenRequest(h: Ptr, verb: *const u16, path: *const u16, version: *const u16, referrer: *const u16, accept: Ptr, flags: u32) -> Ptr;
    fn WinHttpSendRequest(h: Ptr, headers: *const u16, n: u32, body: Ptr, body_n: u32, total: u32, context: usize) -> i32;
    fn WinHttpReceiveResponse(h: Ptr, zero: Ptr) -> i32;
    fn WinHttpQueryHeaders(h: Ptr, what: u32, name: *const u16, out: Ptr, n: *mut u32, index: *mut u32) -> i32;
    fn WinHttpReadData(h: Ptr, out: *mut u8, n: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: Ptr) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn attach_console() {
    unsafe { AttachConsole(u32::MAX) };
}

pub fn ports() -> Res<Vec<Port>> {
    #[cfg(feature = "demo")]
    if let Some(n) = std::env::var("CONTROL_XIAOMI_DEMO").ok().and_then(|n| n.parse().ok()) {
        let link = || Box::new(crate::monitor::tests::Sim::new());
        return Ok((1..=n).map(|key| Port { key, product: 0x27B2, gpu: "Demo", place: [0; 3], link: link() }).collect());
    }
    gpu::find(&display::screens())
}

/// None: unknown.
pub fn is_hdr(key: u32) -> Option<bool> {
    display::screen(key).map(|s| s.hdr)
}

pub fn memory(key: u32, only: bool) -> Box<dyn Memory> {
    Box::new(HandoffFile { key, only })
}

pub fn read_setting(name: &str) -> Option<u32> {
    shell::read_setting(name)
}

pub fn write_setting(name: &str, v: u32) {
    shell::write_setting(name, v)
}

/// Major, minor and build. Not the compatibility version Windows gives old programs.
fn version() -> [u32; 3] {
    let mut v = [0u32; 71];
    v[0] = 276;
    unsafe { RtlGetVersion(v.as_mut_ptr()) };
    [v[1], v[2], v[3]]
}

pub fn system() -> String {
    let [a, b, c] = version();
    format!("Windows {a}.{b}.{c}")
}

/// Windows 10 has neither Mica nor the Windows 11 fonts.
pub fn windows_10() -> bool {
    version()[2] < 22000 || cfg!(debug_assertions) && std::env::var_os("CONTROL_XIAOMI_W10").is_some()
}

pub fn copy_text(s: &str) -> bool {
    let text = wide(s);
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let h = GlobalAlloc(2, text.len() * 2);
        let p = GlobalLock(h);
        let mut ok = !p.is_null();
        if ok {
            std::ptr::copy_nonoverlapping(text.as_ptr(), p.cast(), text.len());
            GlobalUnlock(h);
            ok = !SetClipboardData(13, h).is_null();
        }
        CloseClipboard();
        ok
    }
}

// ---------------------------------------------------------------- Screens turning on

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
#[repr(C)]
struct Subscription {
    callback: unsafe extern "system" fn(*const c_void, u32, *const PowerSetting) -> u32,
    context: *const c_void,
}
#[repr(C)]
struct PowerSetting {
    setting: Guid,
    length: u32,
    state: u32,
}

/// Runs `f` whenever the screens turn on again: after sleep, standby or a lock screen that turned them off.
pub fn on_screens_on(f: impl Fn() + Send + Sync + 'static) {
    struct Watch(Box<dyn Fn() + Send + Sync>, std::sync::atomic::AtomicBool);
    unsafe extern "system" fn changed(context: *const c_void, _: u32, s: *const PowerSetting) -> u32 {
        use std::sync::atomic::Ordering::SeqCst;
        let w = &*context.cast::<Watch>();
        if !s.is_null() && (*s).length >= 4 {
            match (*s).state {
                0 => w.1.store(true, SeqCst),
                1 if w.1.swap(false, SeqCst) => (w.0)(),
                _ => {}
            }
        }
        0
    }
    // Both live as long as the program.
    let context: *const Watch = Box::leak(Box::new(Watch(Box::new(f), false.into())));
    let to = Box::leak(Box::new(Subscription { callback: changed, context: context.cast() }));
    let session_display = Guid(0x2B84_C20E, 0xAD23, 0x4DDF, [0x93, 0xDB, 0x05, 0xFF, 0xBD, 0x7E, 0xFC, 0xA5]);
    let mut handle = std::ptr::null_mut();
    unsafe { PowerSettingRegisterNotification(&session_display, 2, to, &mut handle) };
}

// ---------------------------------------------------------------- Updates

pub const REPO: &str = "koge97/Xiaomi-G-Pro-27i-Controller";

/// Version of the latest release on GitHub. The only time the program uses the network, and only when asked to.
pub fn latest_version() -> Res<String> {
    let body = download("api.github.com", &format!("/repos/{REPO}/releases/latest")).unwrap_or_default();
    match tag(&body) {
        Some(v) => Ok(v),
        None => fail(1, tr("GitHub did not answer. Try again later.", "GitHub no respondió. Inténtalo más tarde.")),
    }
}

fn tag(json: &str) -> Option<String> {
    let v = json.split_once("\"tag_name\"")?.1.split('"').nth(1)?.trim_start_matches('v');
    numbers(v).map(|_| v.to_string())
}

fn numbers(v: &str) -> Option<Vec<u32>> {
    let n: Option<Vec<u32>> = v.split('.').map(|p| p.parse().ok()).collect();
    n.filter(|n| n.len() == 3)
}

pub fn newer(v: &str, than: &str) -> bool {
    numbers(v) > numbers(than)
}

fn download(server: &str, path: &str) -> Option<String> {
    struct Handle(Ptr);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let own = |h: Ptr| (!h.is_null()).then_some(Handle(h));
    let null = std::ptr::null;
    unsafe {
        let session = own(WinHttpOpen(wide("control-xiaomi").as_ptr(), 4, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 8000);
        let server = own(WinHttpConnect(session.0, wide(server).as_ptr(), 443, 0))?;
        let https = 0x0080_0000;
        let r = own(WinHttpOpenRequest(server.0, wide("GET").as_ptr(), wide(path).as_ptr(), null(), null(), std::ptr::null_mut(), https))?;
        if WinHttpSendRequest(r.0, null(), 0, std::ptr::null_mut(), 0, 0, 0) == 0 || WinHttpReceiveResponse(r.0, std::ptr::null_mut()) == 0 {
            return None;
        }
        let (mut status, mut n) = (0u32, 4u32);
        let number = 19 | 0x2000_0000;
        WinHttpQueryHeaders(r.0, number, null(), (&mut status as *mut u32).cast(), &mut n, std::ptr::null_mut());
        let (mut body, mut part) = (Vec::new(), [0u8; 4096]);
        while status == 200 && body.len() < 1 << 20 {
            let mut n = 0;
            if WinHttpReadData(r.0, part.as_mut_ptr(), part.len() as u32, &mut n) == 0 || n == 0 {
                break;
            }
            body.extend(&part[..n as usize]);
        }
        String::from_utf8(body).ok()
    }
}

// ---------------------------------------------------------------- Lock shared with xiaomi-ld

pub struct Lock(Ptr);

impl Lock {
    pub fn acquire() -> Res<Self> {
        let name = wide(r"Local\XiaomiGPro27iDdcBusLock_v2");
        unsafe {
            let mut h = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
            if h.is_null() {
                h = OpenMutexW(0x0010_0001, 0, name.as_ptr());
            }
            if h.is_null() {
                return fail(1, tr("Access to the monitor could not be reserved.", "No se pudo reservar el acceso al monitor."));
            }
            match WaitForSingleObject(h, 10_000) {
                0 | 0x80 => Ok(Lock(h)),
                _ => {
                    CloseHandle(h);
                    fail(1, tr("Another program is using the monitor. Try again.", "Otro programa está usando el monitor. Inténtalo de nuevo."))
                }
            }
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

/// With a single Xiaomi it uses the same file as xiaomi-ld, so both programs agree.
/// With several, each monitor has its own.
struct HandoffFile {
    key: u32,
    only: bool,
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
impl Memory for HandoffFile {
    fn taken(&self) -> bool {
        Self::path(&self.names()[0])
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| s.trim().parse::<i64>().ok())
            .is_some_and(|t| (Self::boot() - t).abs() <= 150_000_000)
    }
    fn remember(&mut self, on: bool) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(tag(r#"{"id":1,"tag_name": "v0.10.2","name":"x"}"#).as_deref(), Some("0.10.2"));
        assert_eq!((tag("{}"), tag(r#""tag_name":"nightly""#)), (None, None));
        assert!(newer("0.10.0", "0.9.9") && !newer("0.7.0", "0.7.0") && !newer("0.6.9", "0.7.0"));
    }
}
