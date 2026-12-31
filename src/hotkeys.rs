//! Global keyboard shortcuts: actions, recording and registration with Windows.
use crate::lang::tr;
use crate::{shell, t};
use std::ffi::c_void;
use std::sync::mpsc::{channel, Receiver, Sender};

#[repr(C)]
#[derive(Default)]
struct Msg {
    hwnd: usize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: [i32; 2],
    private: u32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(h: *mut c_void, id: i32, mods: u32, vk: u32) -> i32;
    fn UnregisterHotKey(h: *mut c_void, id: i32) -> i32;
    fn GetMessageW(m: *mut Msg, h: *mut c_void, a: u32, b: u32) -> i32;
    fn PeekMessageW(m: *mut Msg, h: *mut c_void, a: u32, b: u32, r: u32) -> i32;
    fn PostThreadMessageW(t: u32, m: u32, w: usize, l: isize) -> i32;
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn MapVirtualKeyW(code: u32, kind: u32) -> u32;
    fn GetKeyNameTextW(l: i32, s: *mut u16, n: i32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}

const WM_HOTKEY: u32 = 0x312;
const WM_APPLY: u32 = 0x8000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    BrightnessUp,
    BrightnessDown,
    Hdr,
    DimmingToggle,
    DimmingNext,
    Panel,
    Input(i32),
}

/// Action, registry name and visible text (English, Spanish).
pub const ACTIONS: [(Action, &str, &str, &str); 10] = [
    (Action::BrightnessUp, "AtajoBrilloMas", "Increase brightness", "Subir brillo"),
    (Action::BrightnessDown, "AtajoBrilloMenos", "Decrease brightness", "Bajar brillo"),
    (Action::Hdr, "AtajoHdr", "Turn HDR on or off", "Activar o desactivar HDR"),
    (Action::DimmingToggle, "AtajoLocalDimming", "Local dimming: Off / High", "Local dimming: Off / Alto"),
    (Action::DimmingNext, "AtajoLocalDimmingNivel", "Local dimming: next level", "Local dimming: nivel siguiente"),
    (Action::Panel, "AtajoPanel", "Open the quick panel", "Abrir el panel rápido"),
    (Action::Input(15), "AtajoDp1", "DisplayPort 1 input", "Entrada DisplayPort 1"),
    (Action::Input(16), "AtajoDp2", "DisplayPort 2 input", "Entrada DisplayPort 2"),
    (Action::Input(17), "AtajoHdmi1", "HDMI 1 input", "Entrada HDMI 1"),
    (Action::Input(18), "AtajoHdmi2", "HDMI 2 input", "Entrada HDMI 2"),
];

pub const ALT: u32 = 1;
pub const CTRL: u32 = 2;
pub const SHIFT: u32 = 4;

/// Modifiers in the high half, key in the low half.
pub fn combo(mods: u32, vk: u32) -> u32 {
    mods << 16 | vk
}

/// Requires Ctrl or Alt, except for F1-F24: otherwise a plain letter could no longer be typed.
pub fn valid(c: u32) -> bool {
    let (mods, vk) = (c >> 16, c & 0xFFFF);
    let modifier = matches!(vk, 0x10..=0x12 | 0x14 | 0x5B..=0x5D | 0x90 | 0x91 | 0xA0..=0xA5);
    mods <= 7 && (8..0xFF).contains(&vk) && !modifier && vk != 0x1B && (mods & (CTRL | ALT) != 0 || (0x70..=0x87).contains(&vk))
}

pub fn name(c: u32) -> String {
    let (mods, vk) = (c >> 16, c & 0xFFFF);
    let mut parts: Vec<String> = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, tr("Shift", "Mayús"))]
        .iter()
        .filter(|m| mods & m.0 != 0)
        .map(|m| m.1.to_string())
        .collect();
    parts.push(match vk {
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x20 => tr("Space", "Espacio").into(),
        0x21 => tr("Page Up", "Re Pág").into(),
        0x22 => tr("Page Down", "Av Pág").into(),
        0x23 => tr("End", "Fin").into(),
        0x24 => tr("Home", "Inicio").into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x2D => "Insert".into(),
        0x2E => tr("Delete", "Supr").into(),
        _ => unsafe {
            let mut b = [0u16; 64];
            let n = GetKeyNameTextW((MapVirtualKeyW(vk, 0) << 16) as i32, b.as_mut_ptr(), 64);
            if n > 0 { String::from_utf16_lossy(&b[..n as usize]) } else { t!("Key {vk:02X}", "Tecla {vk:02X}") }
        },
    });
    parts.join(" + ")
}

pub fn escape_down() -> bool {
    unsafe { GetAsyncKeyState(0x1B) < 0 }
}

/// Valid combination being pressed right now. Only polled while recording a shortcut.
pub fn pressed() -> Option<u32> {
    let down = |vk: u32| unsafe { GetAsyncKeyState(vk as i32) < 0 };
    let mods = [(0x12, ALT), (0x11, CTRL), (0x10, SHIFT)].iter().filter(|m| down(m.0)).map(|m| m.1).sum();
    (8..0xFF).filter(|vk| valid(combo(mods, *vk)) && down(*vk)).map(|vk| combo(mods, vk)).next()
}

pub fn load() -> Vec<Option<u32>> {
    ACTIONS.iter().map(|a| shell::read_setting(a.1).filter(|c| valid(*c))).collect()
}

pub fn save(i: usize, c: Option<u32>) {
    shell::write_setting(ACTIONS[i].1, c.unwrap_or(0));
}

/// Assigns `c` to action `i` and removes it from any other action that had it.
pub fn assign(all: &mut [Option<u32>], i: usize, c: Option<u32>) {
    for (k, o) in all.iter_mut().enumerate() {
        if k == i {
            *o = c;
        } else if c.is_some() && *o == c {
            *o = None;
        }
    }
}

type List = Vec<Option<u32>>;

/// Thread that owns the shortcuts: Windows delivers them to the thread that registered them.
pub struct Hotkeys {
    thread: u32,
    list: Sender<List>,
    result: Receiver<Vec<bool>>,
}

impl Hotkeys {
    pub fn start(run: impl Fn(Action) + Send + 'static) -> Self {
        let (id_tx, id_rx) = channel();
        let (list, lists) = channel::<List>();
        let (done, result) = channel();
        std::thread::spawn(move || unsafe {
            let none = std::ptr::null_mut();
            let mut m = Msg::default();
            PeekMessageW(&mut m, none, 0, 0, 0); // creates the message queue
            let _ = id_tx.send(GetCurrentThreadId());
            while GetMessageW(&mut m, none, 0, 0) > 0 {
                if m.message == WM_HOTKEY && m.wparam < ACTIONS.len() {
                    run(ACTIONS[m.wparam].0);
                } else if m.message == WM_APPLY {
                    let Ok(l) = lists.try_recv() else { continue };
                    let ok = (0..ACTIONS.len()).map(|i| {
                        UnregisterHotKey(none, i as i32);
                        i
                    });
                    let ids: Vec<usize> = ok.collect();
                    let ok = ids.iter().map(|&i| match l.get(i).copied().flatten() {
                        Some(c) => {
                            // Holding the keys down only repeats for brightness.
                            let repeat = matches!(ACTIONS[i].0, Action::BrightnessUp | Action::BrightnessDown);
                            RegisterHotKey(none, i as i32, c >> 16 | if repeat { 0 } else { 0x4000 }, c & 0xFFFF) != 0
                        }
                        None => true,
                    });
                    let _ = done.send(ok.collect());
                }
            }
        });
        Hotkeys { thread: id_rx.recv().unwrap_or(0), list, result }
    }

    /// Replaces every shortcut. Returns which ones Windows accepted.
    pub fn apply(&self, l: List) -> Vec<bool> {
        let _ = self.list.send(l);
        unsafe { PostThreadMessageW(self.thread, WM_APPLY, 0, 0) };
        self.result.recv_timeout(std::time::Duration::from_secs(1)).unwrap_or_else(|_| vec![false; ACTIONS.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combinations() {
        assert!(valid(combo(CTRL | ALT, 0x42)) && valid(combo(0, 0x78)) && valid(combo(SHIFT, 0x78)));
        assert!(!valid(combo(0, 0x42)) && !valid(combo(SHIFT, 0x42)) && !valid(combo(CTRL, 0x11)) && !valid(0));
        assert_eq!(name(combo(CTRL | ALT | SHIFT, 0x42)), "Ctrl + Alt + Shift + B");
        assert_eq!(name(combo(CTRL, 0x26)), "Ctrl + ↑");
        let mut l = vec![Some(5), None, Some(7)];
        assign(&mut l, 1, Some(5));
        assert_eq!(l, [None, Some(5), Some(7)]);
        assign(&mut l, 1, None);
        assert_eq!(l, [None, None, Some(7)]);
    }
}
