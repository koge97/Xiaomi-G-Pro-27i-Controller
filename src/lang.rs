//! Interface language: Windows' own by default, or the one chosen in the app.
use crate::os;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static SPANISH: AtomicBool = AtomicBool::new(false);

/// 0 same as the system, 1 English, 2 Spanish.
pub fn setting() -> i32 {
    os::read_setting("Language").filter(|v| *v <= 2).unwrap_or(0) as i32
}

pub fn load() {
    set(match setting() {
        1 => false,
        2 => true,
        _ => system_is_spanish(),
    });
}

#[cfg(windows)]
fn system_is_spanish() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let id = unsafe { GetUserDefaultUILanguage() };
    id & 0x3FF == 0x0A
}

#[cfg(not(windows))]
fn system_is_spanish() -> bool {
    #[cfg(target_os = "macos")]
    if let Some(l) = os::language() {
        return l.starts_with("es");
    }
    let first = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()));
    first.is_some_and(|l| l.starts_with("es"))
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
