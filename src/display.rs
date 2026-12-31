//! Windows displays: which ones are ours, and their HDR switch.
use crate::fail::{fail, Res};
use crate::gpu::nvidia;
use crate::lang::tr;
use crate::protocol::model;
use std::ffi::{c_void, CString};

type Ptr = *mut c_void;

#[link(name = "user32")]
extern "system" {
    fn GetDisplayConfigBufferSizes(flags: u32, paths: *mut u32, modes: *mut u32) -> i32;
    fn QueryDisplayConfig(flags: u32, np: *mut u32, p: Ptr, nm: *mut u32, m: Ptr, topo: Ptr) -> i32;
    fn DisplayConfigGetDeviceInfo(p: Ptr) -> i32;
    fn DisplayConfigSetDeviceInfo(p: Ptr) -> i32;
}

/// A known monitor as Windows sees it.
#[derive(Clone, Debug)]
pub struct Screen {
    pub key: u32,
    pub x: i32,
    /// `\\.\DISPLAYn`.
    pub name: String,
    pub hdr: bool,
    pub hdr_supported: bool,
    /// Adapter (two halves) and target, as in DisplayConfig.
    pub target: [u32; 3],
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
        // Maker (byte order varies) and product code from the EDID.
        let known = |b: Vec<u32>| matches!(b[7] as u16, 0xA961 | 0x61A9) && model((b[7] >> 16) as u16).is_some();
        if !ask(2, 420, target).is_some_and(known) {
            continue;
        }
        let (hdr, hdr_supported) = match ask(15, 36, target) {
            Some(b) => (b[8] == 2, b[5] & 0x10 != 0),
            None => ask(9, 32, target).map_or((false, false), |b| (b[5] & 6 == 2, b[5] & 1 != 0)),
        };
        let name: Vec<u8> = ask(1, 84, [p[0], p[1], p[2]]).map_or(vec![], |b| {
            b[5..].iter().flat_map(|w| [*w as u8, (*w >> 16) as u8]).take_while(|c| *c != 0).collect()
        });
        let name = String::from_utf8_lossy(&name).into_owned();
        // Other drivers have no identifier of their own: Windows' numbers do the job.
        let key = CString::new(name.as_str()).ok().and_then(|n| nvidia::display_id(&n))
            .unwrap_or_else(|| target.iter().fold(0x811C_9DC5, |h: u32, v| (h ^ v).wrapping_mul(0x0100_0193)));
        let x = modes.get(p[3] as usize * MODE + 7).map_or(0, |x| *x as i32);
        out.push(Screen { key, x, name, hdr, hdr_supported, target });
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
pub fn set_hdr(key: u32, on: bool) -> Res<()> {
    let s = screen(key).ok_or(tr("Windows does not list this monitor as an active display.", "Windows no muestra este monitor como pantalla activa."))?;
    if s.hdr == on {
        return Ok(());
    }
    if on && !s.hdr_supported {
        return fail(1, tr("Windows does not offer HDR on this monitor. Turn HDR on in the monitor's menu.", "Windows no ofrece HDR en este monitor. Activa HDR en el menú del monitor."));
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
    fail(1, if on {
        tr("Windows could not turn HDR on.", "Windows no pudo activar HDR.")
    } else {
        tr("Windows could not turn HDR off.", "Windows no pudo desactivar HDR.")
    })
}
