//! Interface language: Windows' own by default, or the one chosen in the app.
use crate::shell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static SPANISH: AtomicBool = AtomicBool::new(false);

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultUILanguage() -> u16;
}

/// 0 same as Windows, 1 English, 2 Spanish.
pub fn setting() -> i32 {
    shell::read_setting("Language").filter(|v| *v <= 2).unwrap_or(0) as i32
}

pub fn load() {
    let windows = || unsafe { GetUserDefaultUILanguage() } & 0x3FF == 0x0A;
    set(match setting() {
        1 => false,
        2 => true,
        _ => windows(),
    });
}

pub fn set(spanish: bool) {
    SPANISH.store(spanish, Relaxed);
}

pub fn es() -> bool {
    SPANISH.load(Relaxed)
}

pub fn tr(en: &'static str, es: &'static str) -> &'static str {
    if self::es() { es } else { en }
}

/// `format!` with one text per language.
#[macro_export]
macro_rules! t {
    ($en:literal, $es:literal $(, $a:expr)*) => {
        if $crate::lang::es() { format!($es $(, $a)*) } else { format!($en $(, $a)*) }
    };
}
