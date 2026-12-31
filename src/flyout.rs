//! Comportamiento del panel de la bandeja: acrílico, posición, animación y cierre al perder el foco.
use crate::shell::{self, wide, Hwnd};
use crate::Flyout;
use slint::{ComponentHandle, PhysicalPosition, Timer, TimerMode, Weak};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
struct Rect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}
#[repr(C)]
struct MonitorInfo {
    size: u32,
    full: Rect,
    work: Rect,
    flags: u32,
}

#[link(name = "user32")]
extern "system" {
    fn GetCursorPos(p: *mut Point) -> i32;
    fn MonitorFromPoint(p: Point, flags: u32) -> *mut c_void;
    fn GetMonitorInfoW(m: *mut c_void, i: *mut MonitorInfo) -> i32;
    fn GetWindowRect(h: Hwnd, r: *mut Rect) -> i32;
    fn SetWindowPos(h: Hwnd, after: Hwnd, x: i32, y: i32, w: i32, hh: i32, flags: u32) -> i32;
    fn GetWindowLongPtrW(h: Hwnd, i: i32) -> isize;
    fn SetWindowLongPtrW(h: Hwnd, i: i32, v: isize) -> isize;
    fn GetForegroundWindow() -> Hwnd;
    fn SetForegroundWindow(h: Hwnd) -> i32;
    fn FindWindowW(class: *const u16, title: *const u16) -> Hwnd;
    fn GetDpiForWindow(h: Hwnd) -> u32;
}
#[link(name = "dwmapi", kind = "raw-dylib")]
extern "system" {
    fn DwmSetWindowAttribute(h: Hwnd, attr: u32, v: *const c_void, size: u32) -> i32;
    fn DwmExtendFrameIntoClientArea(h: Hwnd, margins: *const [i32; 4]) -> i32;
}

const NOSIZE_NOACTIVATE: u32 = 0x1 | 0x10;
const OPEN: Duration = Duration::from_millis(220);
const CLOSE: Duration = Duration::from_millis(130);

fn dwm(h: Hwnd, attr: u32, v: u32) -> bool {
    unsafe { DwmSetWindowAttribute(h, attr, (&v as *const u32).cast(), 4) == 0 }
}

/// Fondo Mica en toda la ventana, barra de título incluida. False si este Windows no lo admite.
pub fn mica(w: &slint::Window) -> bool {
    shell::hwnd(w).is_some_and(|h| dwm(h, 38, 2) && unsafe { DwmExtendFrameIntoClientArea(h, &[-1; 4]) } == 0)
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Closed,
    Opening,
    Open,
    Closing,
}

/// Posición final y desplazamiento de entrada para un panel de `w`x`h`.
fn place(full: Rect, work: Rect, w: i32, h: i32, scale: f32) -> (i32, i32, i32) {
    let gap = (12.0 * scale) as i32;
    let bar = (48.0 * scale) as i32;
    let top = work.t > full.t;
    let left = work.l > full.l;
    // Con la barra oculta automáticamente, el área útil es toda la pantalla.
    let hidden = work.t == full.t && work.b == full.b && work.l == full.l && work.r == full.r;
    let x = if left { work.l + gap } else { work.r - w - gap };
    if top {
        return (x, work.t + gap, -(h + gap));
    }
    (x, work.b - h - gap - if hidden { bar } else { 0 }, h + gap)
}

pub struct Controller {
    ui: Weak<Flyout>,
    me: RefCell<std::rc::Weak<Controller>>,
    timer: Timer,
    state: Cell<State>,
    since: Cell<Instant>,
    rest: Cell<(i32, i32, i32)>,
    focused: Cell<bool>,
    shown_before: Cell<bool>,
}

impl Controller {
    pub fn new(ui: &Flyout) -> Rc<Self> {
        let c = Rc::new(Controller {
            ui: ui.as_weak(),
            me: Default::default(),
            timer: Timer::default(),
            state: Cell::new(State::Closed),
            since: Cell::new(Instant::now()),
            rest: Default::default(),
            focused: Cell::new(false),
            shown_before: Cell::new(false),
        });
        *c.me.borrow_mut() = Rc::downgrade(&c);
        c
    }

    fn enter(&self, s: State) {
        self.state.set(s);
        self.since.set(Instant::now());
        let every = match s {
            State::Closed => return self.timer.stop(),
            State::Open => 50,
            _ => 5,
        };
        let me = self.me.borrow().clone();
        self.timer.start(TimerMode::Repeated, Duration::from_millis(every), move || {
            if let Some(c) = me.upgrade() {
                c.tick();
            }
        });
    }

    /// Clic en el icono. Devuelve true si se abrió.
    pub fn toggle(&self) -> bool {
        match self.state.get() {
            State::Opening | State::Open => self.close(),
            State::Closing => {}
            // El propio clic en la barra quita el foco y cierra el panel: no reabrirlo.
            State::Closed if self.shown_before.get() && self.since.get().elapsed() < Duration::from_millis(250) => {}
            State::Closed => return self.open(),
        }
        false
    }

    fn open(&self) -> bool {
        let Some(ui) = self.ui.upgrade() else { return false };
        let dark = shell::taskbar_dark();
        ui.set_dark(dark);
        ui.invoke_reset();
        // La primera vez aún no se puede preparar la ventana: aparece fuera de la pantalla.
        if !self.shown_before.replace(true) {
            ui.window().set_position(PhysicalPosition::new(-32000, -32000));
        }
        if ui.show().is_err() {
            return false;
        }
        let Some(h) = shell::hwnd(ui.window()) else { return false };
        unsafe {
            dwm(h, 13, 1); // oculta mientras se prepara
            dwm(h, 3, 1); // sin la animación estándar de ventanas
            dwm(h, 20, dark as u32);
            dwm(h, 33, 2); // esquinas redondeadas
            DwmExtendFrameIntoClientArea(h, &[-1; 4]);
            dwm(h, 38, 3); // acrílico de paneles temporales
            // Sin botón en la barra de tareas ni en Alt+Tab.
            let ex = GetWindowLongPtrW(h, -20);
            SetWindowLongPtrW(h, -20, ex & !0x4_0000 | 0x80);
            // Sin menú de sistema: si no, Windows dibuja su botón de cerrar sobre el panel.
            SetWindowLongPtrW(h, -16, GetWindowLongPtrW(h, -16) & !0x8_0000);

            let mut p = Point::default();
            GetCursorPos(&mut p);
            let mut i = MonitorInfo { size: 40, full: Rect::default(), work: Rect::default(), flags: 0 };
            GetMonitorInfoW(MonitorFromPoint(p, 2), &mut i);
            // Mover primero: si la pantalla tiene otra escala, el tamaño cambia.
            SetWindowPos(h, std::ptr::null_mut(), i.work.l, i.work.t, 0, 0, NOSIZE_NOACTIVATE | 0x4);
            let mut r = Rect::default();
            GetWindowRect(h, &mut r);
            let scale = GetDpiForWindow(h) as f32 / 96.0;
            self.rest.set(place(i.full, i.work, r.r - r.l, r.b - r.t, scale));
            self.move_to(h, 1.0);
            dwm(h, 13, 0);
            SetForegroundWindow(h);
        }
        self.focused.set(false);
        self.enter(State::Opening);
        if !shell::animations() {
            self.move_to(h, 0.0);
            self.enter(State::Open);
        }
        true
    }

    pub fn close(&self) {
        if matches!(self.state.get(), State::Opening | State::Open) {
            self.enter(State::Closing);
        }
    }

    /// 0 = en su sitio, 1 = escondido. Va justo debajo de la barra de tareas para salir por detrás de ella.
    fn move_to(&self, h: Hwnd, hidden: f32) {
        let (x, y, travel) = self.rest.get();
        unsafe {
            // Con una aplicación a pantalla completa la barra deja de estar por encima: no seguirla.
            let bar = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
            let on_top = !bar.is_null() && GetWindowLongPtrW(bar, -20) & 8 != 0;
            let after = if on_top { bar } else { -1isize as Hwnd };
            SetWindowPos(h, after, x, y + (travel as f32 * hidden) as i32, 0, 0, NOSIZE_NOACTIVATE);
        }
    }

    fn tick(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let Some(h) = shell::hwnd(ui.window()) else { return };
        let t = self.since.get().elapsed().as_secs_f32();
        match self.state.get() {
            State::Opening => {
                let k = (t / OPEN.as_secs_f32()).min(1.0);
                self.move_to(h, (1.0 - k).powi(4));
                if k == 1.0 {
                    self.enter(State::Open);
                }
            }
            State::Open => {
                let front = unsafe { GetForegroundWindow() } == h;
                if self.focused.get() && !front {
                    self.close();
                }
                self.focused.set(self.focused.get() || front);
            }
            State::Closing => {
                let k = (t / CLOSE.as_secs_f32()).min(1.0);
                self.move_to(h, k * k);
                if k == 1.0 {
                    dwm(h, 13, 1);
                    let _ = ui.hide();
                    self.enter(State::Closed);
                }
            }
            State::Closed => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posicion_segun_la_barra() {
        let full = Rect { l: 0, t: 0, r: 2560, b: 1440 };
        let p = |work| place(full, work, 360, 340, 1.0);
        assert_eq!(p(Rect { b: 1392, ..full }), (2188, 1040, 352));
        assert_eq!(p(full), (2188, 1040, 352)); // barra oculta automáticamente
        assert_eq!(p(Rect { t: 48, ..full }), (2188, 60, -352));
        assert_eq!(p(Rect { l: 48, ..full }).0, 60);
    }
}
