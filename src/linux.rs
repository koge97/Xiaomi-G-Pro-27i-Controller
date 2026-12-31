//! What the program needs from Linux: the graphics card's I2C buses, `/dev/i2c-*`.
//! Not tested on a real monitor.
use crate::fail::{fail, Res, NOT_FOUND, NO_ACCESS};
use crate::lang::tr;
use crate::monitor::{Link, Memory};
use crate::protocol::edid_product;
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI8, Ordering::Relaxed};

extern "C" {
    fn ioctl(fd: i32, request: usize, arg: *mut Transfer) -> i32;
    fn flock(fd: i32, operation: i32) -> i32;
}

#[repr(C)]
struct Message {
    address: u16,
    flags: u16,
    length: u16,
    data: *mut u8,
}
#[repr(C)]
struct Transfer {
    messages: *mut Message,
    count: u32,
}
const I2C_RDWR: usize = 0x0707;
const READ: u16 = 1;
const DDC: u16 = 0x37;
const EDID: u16 = 0x50;

pub struct Port {
    pub key: u32,
    pub product: u16,
    pub gpu: &'static str,
    pub place: [usize; 3],
    pub link: Box<dyn Link>,
}

struct Bus(File);

impl Bus {
    fn transfer(&self, address: u16, flags: u16, data: &mut [u8]) -> bool {
        let mut m = Message { address, flags, length: data.len() as u16, data: data.as_mut_ptr() };
        unsafe { ioctl(self.0.as_raw_fd(), I2C_RDWR, &mut Transfer { messages: &mut m, count: 1 }) == 1 }
    }
}

impl Link for Bus {
    fn send(&mut self, message: &[u8]) -> bool {
        self.transfer(DDC, 0, &mut message[1..].to_vec()) // the kernel adds the address
    }
    fn receive(&mut self, buffer: &mut [u8]) -> bool {
        buffer.fill(0);
        self.transfer(DDC, READ, buffer)
    }
}

/// Only buses that belong to a graphics card: the motherboard's reach the memory modules and sensors.
fn is_video(name: &str) -> bool {
    let name = name.to_lowercase();
    let board = ["smbus", "piix4", "i801"].iter().any(|w| name.contains(w));
    !board && ["amdgpu", "nvidia", "nvkm", "nouveau", "i915", "xe ", "gmbus", "aux", "dpmst", "ddc"].iter().any(|w| name.contains(w))
}

pub fn ports() -> Res<Vec<Port>> {
    #[cfg(feature = "demo")]
    if let Ok(n) = std::env::var("CONTROL_XIAOMI_DEMO") {
        return demo(n.parse().unwrap_or(1));
    }
    let mut numbers: Vec<u32> = std::fs::read_dir("/sys/class/i2c-dev").into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_prefix("i2c-")?.parse().ok()).collect();
    numbers.sort();
    let (mut ports, mut denied) = (Vec::new(), false);
    for n in numbers {
        let name = std::fs::read_to_string(format!("/sys/class/i2c-dev/i2c-{n}/name")).unwrap_or_default();
        if !is_video(&name) {
            continue;
        }
        let bus = match OpenOptions::new().read(true).write(true).open(format!("/dev/i2c-{n}")) {
            Ok(f) => Bus(f),
            Err(e) => {
                denied |= e.kind() == std::io::ErrorKind::PermissionDenied;
                continue;
            }
        };
        let mut edid = [0u8; 128];
        if bus.transfer(EDID, 0, &mut [0]) && bus.transfer(EDID, READ, &mut edid) {
            if let Some(product) = edid_product(&edid) {
                ports.push(Port { key: n, product, gpu: "Linux i2c", place: [n as usize, 0, 0], link: Box::new(bus) });
            }
        }
    }
    if ports.is_empty() {
        return fail(if denied { NO_ACCESS } else { NOT_FOUND }, if denied {
            tr("No permission to use /dev/i2c-*. Run it with sudo or join the i2c group.", "Sin permiso para usar /dev/i2c-*. Ejecútalo con sudo o únete al grupo i2c.")
        } else {
            tr("Xiaomi G Pro 27i not found. Check that it is on, and load the driver with: sudo modprobe i2c-dev",
               "No se encontró el Xiaomi G Pro 27i. Revisa que esté encendido y carga el controlador con: sudo modprobe i2c-dev")
        });
    }
    Ok(ports)
}

/// Simulated monitors, to work on the interface without a real one.
#[cfg(feature = "demo")]
fn demo(n: u32) -> Res<Vec<Port>> {
    if n == 0 {
        return fail(NOT_FOUND, tr("Xiaomi G Pro 27i not found.", "No se encontró el Xiaomi G Pro 27i."));
    }
    let link = || Box::new(crate::monitor::tests::Sim::new());
    Ok((1..=n).map(|key| Port { key, product: 0x27B2, gpu: "Demo", place: [0; 3], link: link() }).collect())
}

/// There is no common way to know. The GNOME app asks the desktop; on the command line, `--hdr` says so.
static HDR: AtomicI8 = AtomicI8::new(-1);

pub fn assume_hdr() {
    know_hdr(Some(true));
}

pub fn know_hdr(on: Option<bool>) {
    HDR.store(on.map_or(-1, |on| on as i8), Relaxed);
}

pub fn is_hdr(_: u32) -> Option<bool> {
    match HDR.load(Relaxed) {
        -1 => None,
        v => Some(v == 1),
    }
}

pub fn set_hdr(_: u32, _: bool) -> Res<()> {
    fail(1, tr("On Linux, turn HDR on or off in the desktop settings.", "En Linux, activa o desactiva HDR en los ajustes del escritorio."))
}

/// Erased by the system when the session ends.
fn runtime(name: &str) -> Option<PathBuf> {
    let user = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    Some(user.filter(|p| p.is_absolute()).unwrap_or("/run".into()).join(format!("control-xiaomi-{name}")))
}

struct Mark(Option<PathBuf>);

impl Memory for Mark {
    fn taken(&self) -> bool {
        self.0.as_ref().is_some_and(|p| p.exists())
    }
    fn remember(&mut self, taken: bool) {
        if let Some(p) = &self.0 {
            let _ = if taken { std::fs::write(p, "") } else { std::fs::remove_file(p) };
        }
    }
}

pub fn memory(key: u32, _: bool) -> Box<dyn Memory> {
    Box::new(Mark(runtime(&format!("{key}.taken"))))
}

/// One program at a time on the bus. Released when closed.
pub struct Lock(#[allow(dead_code)] Option<File>);

impl Lock {
    pub fn acquire() -> Res<Self> {
        let file = runtime("lock").and_then(|p| OpenOptions::new().create(true).truncate(false).write(true).open(p).ok());
        if let Some(f) = &file {
            unsafe { flock(f.as_raw_fd(), 2) };
        }
        Ok(Lock(file))
    }
}

/// `~/.config`, or wherever the user keeps it.
pub fn config_dir() -> Option<PathBuf> {
    let set = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    set.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))
}

fn settings() -> Option<PathBuf> {
    Some(config_dir()?.join("control-xiaomi/settings"))
}

/// One `Name=number` per line.
pub fn read_setting(name: &str) -> Option<u32> {
    let text = std::fs::read_to_string(settings()?).ok()?;
    text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=')?.trim().parse().ok())
}

pub fn write_setting(name: &str, v: u32) {
    let Some(path) = settings() else { return };
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut text: String = old.lines().filter(|l| l.split('=').next() != Some(name)).map(|l| format!("{l}\n")).collect();
    text += &format!("{name}={v}\n");
    let _ = path.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(path, text);
}

pub fn system() -> String {
    format!("Linux {}", std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_video_buses() {
        for n in ["NVIDIA i2c adapter 3 at 1:00.0", "AMDGPU DM aux hw bus 1", "i915 gmbus dpb", "AUX B/DDI B/PHY B"] {
            assert!(is_video(n), "{n}");
        }
        for n in ["SMBus I801 adapter at efa0", "SMBus PIIX4 adapter port 0 at 0b00", "Synopsys DesignWare I2C adapter", ""] {
            assert!(!is_video(n), "{n}");
        }
    }
}
