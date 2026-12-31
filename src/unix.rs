//! What Linux and macOS share: settings, the lock and the notes that last one session.
use crate::fail::Res;
use crate::monitor::{Link, Memory};
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI8, Ordering::Relaxed};

extern "C" {
    fn flock(fd: i32, operation: i32) -> i32;
}

pub struct Port {
    pub key: u32,
    pub product: u16,
    pub gpu: &'static str,
    pub place: [usize; 3],
    pub link: Box<dyn Link>,
}

/// Simulated monitors, to work on the interface without a real one.
#[cfg(feature = "demo")]
pub fn demo(n: u32) -> Res<Vec<Port>> {
    if n == 0 {
        return crate::fail::fail(crate::fail::NOT_FOUND, crate::lang::tr("Xiaomi G Pro 27i not found.", "No se encontró el Xiaomi G Pro 27i."));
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

pub fn known_hdr() -> Option<bool> {
    match HDR.load(Relaxed) {
        -1 => None,
        v => Some(v == 1),
    }
}

/// Erased by the system when the session ends.
fn runtime(name: &str) -> Option<PathBuf> {
    let (variable, common) = if cfg!(target_os = "macos") { ("TMPDIR", "/tmp") } else { ("XDG_RUNTIME_DIR", "/run") };
    let user = std::env::var_os(variable).map(PathBuf::from);
    Some(user.filter(|p| p.is_absolute()).unwrap_or(common.into()).join(format!("control-xiaomi-{name}")))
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

/// `~/.config`, or wherever the user keeps it; on macOS, Application Support.
pub fn config_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support"));
    }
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

