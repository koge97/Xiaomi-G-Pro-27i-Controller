//! Integración con el escritorio: instancia única, inicio con Windows, tema e icono de la bandeja.
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::ffi::{c_char, c_void};

pub type Hwnd = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn CreateEventW(sa: *mut c_void, manual: i32, initial: i32, name: *const u16) -> *mut c_void;
    fn SetEvent(h: *mut c_void) -> i32;
    fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
    fn GetLastError() -> u32;
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(lib: *mut c_void, name: *const c_char) -> *mut c_void;
}
#[link(name = "user32")]
extern "system" {
    fn AllowSetForegroundWindow(pid: u32) -> i32;
    fn SetForegroundWindow(h: Hwnd) -> i32;
    fn GetForegroundWindow() -> Hwnd;
    fn IsIconic(h: Hwnd) -> i32;
    fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn GetSystemMetricsForDpi(i: i32, dpi: u32) -> i32;
    fn GetDpiForWindow(h: Hwnd) -> u32;
    fn LoadImageW(inst: *mut c_void, name: *const u16, kind: u32, w: i32, h: i32, flags: u32) -> *mut c_void;
    fn SendMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    fn SystemParametersInfoW(a: u32, b: u32, p: *mut c_void, f: u32) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(k: isize, sub: *const u16, name: *const u16, flags: u32, ty: *mut u32, data: *mut c_void, size: *mut u32) -> i32;
    fn RegSetKeyValueW(k: isize, sub: *const u16, name: *const u16, ty: u32, data: *const c_void, size: u32) -> i32;
    fn RegDeleteKeyValueW(k: isize, sub: *const u16, name: *const u16) -> i32;
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn hwnd(w: &slint::Window) -> Option<Hwnd> {
    let handle = w.window_handle();
    let raw = handle.window_handle().ok()?.as_raw();
    match raw {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as Hwnd),
        _ => None,
    }
}

/// Pone el icono incrustado en la barra de título y en la de tareas, cada uno a su tamaño exacto.
pub fn set_icon(w: &slint::Window) {
    let Some(h) = hwnd(w) else { return };
    unsafe {
        let dpi = GetDpiForWindow(h);
        for (which, metric) in [(0, 49), (1, 11)] {
            let n = GetSystemMetricsForDpi(metric, dpi);
            // LR_SHARED: Windows lo reutiliza y lo libera.
            let icon = LoadImageW(GetModuleHandleW(std::ptr::null()), 1 as *const u16, 1, n, n, 0x8000);
            if !icon.is_null() {
                SendMessageW(h, 0x80, which, icon as isize);
            }
        }
    }
}

/// Opción "Efectos de animación" de Windows.
pub fn animations() -> bool {
    let mut on = 1i32;
    unsafe { SystemParametersInfoW(0x1042, 0, (&mut on as *mut i32).cast(), 0) };
    on != 0
}

pub fn to_front(w: &slint::Window) {
    if let Some(h) = hwnd(w) {
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, 9); // SW_RESTORE
            }
            SetForegroundWindow(h);
        }
    }
}

// ---------------------------------------------------------------- Instancia única

pub struct Instance(usize);

impl Instance {
    /// None si ya hay otra copia abierta; con `show`, le pide que muestre su ventana.
    pub fn first(show: bool) -> Option<Self> {
        unsafe {
            let h = CreateEventW(std::ptr::null_mut(), 0, 0, wide(r"Local\ControlXiaomiMostrar").as_ptr());
            if !h.is_null() && GetLastError() == 183 {
                if show {
                    AllowSetForegroundWindow(u32::MAX);
                    SetEvent(h);
                }
                return None;
            }
            Some(Instance(h as usize))
        }
    }
    pub fn on_second_start(self, f: impl Fn() + Send + 'static) {
        if self.0 != 0 {
            std::thread::spawn(move || {
                while unsafe { WaitForSingleObject(self.0 as *mut c_void, u32::MAX) } == 0 {
                    f();
                }
            });
        }
    }
}

// ---------------------------------------------------------------- Registro

const HKCU: isize = 0x8000_0001u32 as i32 as isize;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "ControlXiaomi";

fn command() -> Option<Vec<u16>> {
    Some(wide(&format!("\"{}\" --bandeja", std::env::current_exe().ok()?.display())))
}

/// Cierto solo si la entrada apunta a este ejecutable.
pub fn autostart() -> bool {
    let mut buf = [0u16; 1024];
    let mut size = size_of_val(&buf) as u32;
    let r = unsafe {
        RegGetValueW(HKCU, wide(RUN).as_ptr(), wide(NAME).as_ptr(), 2, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size)
    };
    r == 0 && command().is_some_and(|c| buf[..size as usize / 2] == c[..])
}

pub fn set_autostart(on: bool) {
    unsafe {
        if !on {
            RegDeleteKeyValueW(HKCU, wide(RUN).as_ptr(), wide(NAME).as_ptr());
        } else if let Some(c) = command() {
            RegSetKeyValueW(HKCU, wide(RUN).as_ptr(), wide(NAME).as_ptr(), 1, c.as_ptr().cast(), size_of_val(&c[..]) as u32);
        }
    }
}

fn read_dword(sub: &str, name: &str) -> Option<u32> {
    let (mut v, mut size) = (0u32, 4u32);
    let r = unsafe {
        RegGetValueW(HKCU, wide(sub).as_ptr(), wide(name).as_ptr(), 0x10, std::ptr::null_mut(), (&mut v as *mut u32).cast(), &mut size)
    };
    (r == 0).then_some(v)
}

const SETTINGS: &str = r"Software\ControlXiaomi";

pub fn read_setting(name: &str) -> Option<u32> {
    read_dword(SETTINGS, name)
}

pub fn write_setting(name: &str, v: u32) {
    unsafe { RegSetKeyValueW(HKCU, wide(SETTINGS).as_ptr(), wide(name).as_ptr(), 4, (&v as *const u32).cast(), 4) };
}

/// Opción "Local dimming automático".
pub fn auto_dimming() -> bool {
    read_setting("AutoDimming") == Some(1)
}

/// Diseño del panel rápido: 0 completo, 1 brillo por monitor.
pub fn panel_layout() -> i32 {
    (read_setting("PanelLayout") == Some(1)) as i32
}

pub fn is_front(w: &slint::Window) -> bool {
    hwnd(w).is_some_and(|h| h == unsafe { GetForegroundWindow() })
}

/// Tema de la barra de tareas y los paneles, que puede ser distinto del de las aplicaciones.
pub fn taskbar_dark() -> bool {
    read_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme") == Some(0)
}

/// El menú contextual sigue el tema de las aplicaciones. Función sin nombre de uxtheme (135, SetPreferredAppMode); si falta, queda claro.
pub fn themed_menus() {
    unsafe {
        let lib = LoadLibraryExW(wide("uxtheme.dll").as_ptr(), std::ptr::null_mut(), 0x800);
        if lib.is_null() {
            return;
        }
        let set = GetProcAddress(lib, 135 as *const c_char);
        let flush = GetProcAddress(lib, 136 as *const c_char);
        if !set.is_null() && !flush.is_null() {
            let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
            let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
            set(1);
            flush();
        }
    }
}

// ---------------------------------------------------------------- Icono

/// Monitor con la mitad derecha encendida, dibujado al tamaño exacto que pide Windows.
pub fn tray_icon(dark: bool) -> Image {
    let n = unsafe { GetSystemMetrics(49) }.clamp(16, 64) as u32;
    let inside = |x: f32, y: f32| {
        let rounded = |l: f32, t: f32, r: f32, b: f32, rad: f32| {
            let dx = (l + rad - x).max(x - (r - rad)).max(0.0);
            let dy = (t + rad - y).max(y - (b - rad)).max(0.0);
            x >= l && x <= r && y >= t && y <= b && dx * dx + dy * dy <= rad * rad
        };
        let frame = rounded(1.0, 2.0, 15.0, 12.0, 2.0) && !rounded(2.0, 3.0, 14.0, 11.0, 1.0);
        let lit = (8.0..=13.0).contains(&x) && (4.0..=10.0).contains(&y);
        let neck = (7.0..=9.0).contains(&x) && (12.0..=13.0).contains(&y);
        let foot = (5.0..=11.0).contains(&x) && (13.0..=14.0).contains(&y);
        frame || lit || neck || foot
    };
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(n, n);
    let c = if dark { 255 } else { 0 };
    const K: u32 = 8;
    let step = 16.0 / (n * K) as f32;
    for (i, p) in buf.make_mut_slice().iter_mut().enumerate() {
        let (px, py) = (i as u32 % n, i as u32 / n);
        let hits = (0..K * K)
            .filter(|s| inside(((px * K + s % K) as f32 + 0.5) * step, ((py * K + s / K) as f32 + 0.5) * step))
            .count() as u32;
        *p = Rgba8Pixel { r: c, g: c, b: c, a: (hits * 255 / (K * K)) as u8 };
    }
    Image::from_rgba8(buf)
}
