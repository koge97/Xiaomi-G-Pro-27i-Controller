//! Finds the monitors through whichever graphics driver they are connected to.
use crate::display::Screen;
use crate::fail::{fail, Res, NOT_FOUND};
use crate::lang::tr;
use crate::monitor::Link;
use std::ffi::{c_char, c_void};

mod amd;
mod intel;
pub mod nvidia;

type Ptr = *mut c_void;

pub struct Port {
    /// Tells identical monitors apart; the same one `Screen` uses.
    pub key: u32,
    pub product: u16,
    pub gpu: &'static str,
    /// Changes if the monitor moves to another connector.
    pub place: [usize; 3],
    pub link: Box<dyn Link>,
}

/// Known monitors, from left to right. Never talks to any other.
pub fn find(screens: &[Screen]) -> Res<Vec<Port>> {
    let mut all: Vec<Port> = Vec::new();
    for port in nvidia::find().into_iter().chain(amd::find(screens)).chain(intel::find(screens)) {
        if all.iter().all(|p| p.key != port.key) {
            all.push(port);
        }
    }
    if all.is_empty() {
        return fail(NOT_FOUND, tr(
            "Xiaomi G Pro 27i not found. Check that it is on and connected to the graphics card.",
            "No se encontró el Xiaomi G Pro 27i. Revisa que esté encendido y conectado a la tarjeta gráfica.",
        ));
    }
    all.sort_by_key(|p| screens.iter().find(|s| s.key == p.key).map_or(i32::MAX, |s| s.x));
    Ok(all)
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: Ptr, flags: u32) -> Ptr;
    fn GetProcAddress(lib: Ptr, name: *const c_char) -> Ptr;
}

/// A driver library, only ever taken from the Windows system folder.
struct Library(Ptr);

impl Library {
    fn open(name: &str) -> Option<Self> {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let lib = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), 0x800) };
        (!lib.is_null()).then_some(Library(lib))
    }
    /// # Safety
    /// `F` must be the real type of the function.
    unsafe fn get<F: Copy>(&self, name: &std::ffi::CStr) -> Option<F> {
        let p = GetProcAddress(self.0, name.as_ptr());
        as_function(p)
    }
}

unsafe fn as_function<F: Copy>(p: Ptr) -> Option<F> {
    assert_eq!(size_of::<F>(), size_of::<Ptr>());
    (!p.is_null()).then(|| std::mem::transmute_copy(&p))
}
