//! What the program needs from Linux: the graphics card's I2C buses, `/dev/i2c-*`.
//! Not tested on a real monitor.
use crate::fail::{fail, Res, NOT_FOUND, NO_ACCESS};
use crate::lang::tr;
use crate::monitor::Link;
use crate::protocol::edid_product;
pub use crate::unix::*;
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;

extern "C" {
    fn ioctl(fd: i32, request: usize, arg: *mut Transfer) -> i32;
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

pub fn set_hdr(_: u32, _: bool) -> Res<()> {
    fail(1, tr("On Linux, turn HDR on or off in the desktop settings.", "En Linux, activa o desactiva HDR en los ajustes del escritorio."))
}

pub fn is_hdr(_: u32) -> Option<bool> {
    known_hdr()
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
