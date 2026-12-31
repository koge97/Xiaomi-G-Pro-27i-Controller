//! Every connected monitor and what can be asked of them.
use crate::fail::{Fail, Res, LOCKED, NOT_FOUND};
use crate::lang::tr;
use crate::monitor::{Monitor, Status};
use crate::os;
use crate::protocol::{model, Level};
use std::collections::HashMap;
use std::fmt::Write;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Job {
    Refresh,
    Brightness(u8),
    Contrast(u8),
    Level(Level),
    /// Off if it is on, High if it is off.
    Toggle,
    Input(u8),
    Hdr(bool),
    /// HDR changed, through this app or elsewhere (Win+Alt+B, a game...).
    HdrSeen(bool),
    /// The monitor may have gone back to its own level: apply the kept one.
    Restore,
    /// Changes the brightness for a moment, to tell which monitor this is. Only the Mac app asks for it.
    #[allow(dead_code)]
    Identify,
}

/// Work for a specific monitor. Monitor 0: the first one found.
pub type Task = (u32, Job);

/// Time the monitor takes to answer again after switching between SDR and HDR.
pub const SETTLE: Duration = Duration::from_millis(2500);

/// How long a monitor being identified looks different.
const BLINK: Duration = Duration::from_millis(1200);

/// Of several queued changes of the same kind for one monitor, only the last matters.
pub fn compact(tasks: Vec<Task>) -> Vec<Task> {
    let kind = |t: &Task| (t.0, std::mem::discriminant(&t.1));
    (0..tasks.len()).filter(|&i| !tasks[i + 1..].iter().any(|t| kind(t) == kind(&tasks[i]))).map(|i| tasks[i]).collect()
}

/// "Keep the level" option, and the level kept for each mode.
pub fn keeps() -> bool {
    os::read_setting("KeepLevel").or_else(|| os::read_setting("AutoDimming")) == Some(1)
}

pub fn set_keeps(on: bool) {
    os::write_setting("KeepLevel", on as u32);
}

fn setting(hdr: bool) -> &'static str {
    if hdr { "LevelHdr" } else { "LevelSdr" }
}

pub fn kept(hdr: bool) -> Level {
    let default = if hdr { Level::High } else { Level::Off };
    os::read_setting(setting(hdr)).map_or(default, |v| Level::from_index(v as i32))
}

pub fn keep(hdr: bool, level: Level) {
    os::write_setting(setting(hdr), level as u32);
}

/// Turning the option on must not change what is on screen: the current level becomes the kept one.
/// Except Off in HDR, which is just how the monitor starts.
pub fn start_keeping(hdr: bool, now: Level) {
    if !(hdr && now == Level::Off) {
        keep(hdr, now);
    }
}

struct Unit {
    monitor: Monitor,
    product: u16,
    gpu: &'static str,
    place: [usize; 3],
}

#[derive(Default)]
pub struct Hub {
    /// In display order.
    pub order: Vec<u32>,
    units: HashMap<u32, Unit>,
    hdr: HashMap<u32, bool>,
}

impl Hub {
    /// Updates the list of connected monitors.
    pub fn scan(&mut self) -> Res<()> {
        let ports = os::ports().inspect_err(|_| {
            self.order.clear();
            self.units.clear();
        })?;
        let mut before = std::mem::take(&mut self.units);
        self.order = ports.iter().map(|p| p.key).collect();
        let only = ports.len() == 1;
        for p in ports {
            let memory = os::memory(p.key, only);
            let unit = match before.remove(&p.key).filter(|u| u.place == p.place) {
                Some(mut u) => {
                    u.monitor.memory = memory;
                    u
                }
                None => Unit { monitor: Monitor::new(p.link, memory), product: p.product, gpu: p.gpu, place: p.place },
            };
            self.units.insert(p.key, unit);
        }
        Ok(())
    }

    pub fn resolve(&self, key: u32) -> u32 {
        if self.order.contains(&key) { key } else { self.order.first().copied().unwrap_or(key) }
    }

    /// Who a task is for. Restoring "monitor 0" means all of them: it is asked before knowing which there are.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn targets(&self, (key, job): Task) -> Vec<u32> {
        if key == 0 && job == Job::Restore { self.order.clone() } else { vec![self.resolve(key)] }
    }

    /// Start over with this monitor next time.
    pub fn forget(&mut self, key: u32) {
        self.units.remove(&key);
    }

    pub fn name(&self, key: u32) -> &'static str {
        self.units.get(&key).and_then(|u| model(u.product)).map_or("Xiaomi G Pro 27i", |m| m.name)
    }

    fn monitor(&mut self, key: u32) -> Res<&mut Monitor> {
        if !self.units.contains_key(&key) {
            self.scan()?;
        }
        match self.units.get_mut(&key) {
            Some(u) => Ok(&mut u.monitor),
            None => Err(Fail { code: NOT_FOUND, text: tr("That monitor is no longer connected.", "Ese monitor ya no está conectado.").into() }),
        }
    }

    pub fn run(&mut self, key: u32, job: Job) -> Res<()> {
        match job {
            Job::Refresh => return Ok(()),
            Job::Hdr(on) => {
                os::set_hdr(key, on)?;
                return self.hdr_changed(key, on);
            }
            Job::HdrSeen(on) => return self.hdr_changed(key, on),
            Job::Restore => return self.restore(key),
            _ => {}
        }
        let _lock = os::Lock::acquire()?;
        let hdr = os::is_hdr(key).unwrap_or(false);
        let m = self.monitor(key)?;
        let level = match job {
            Job::Brightness(v) => return m.set_brightness(v, hdr),
            Job::Contrast(v) => return m.set_contrast(v),
            Job::Input(i) => return m.set_input(i),
            Job::Identify => {
                let was = m.status()?.brightness;
                let shown = m.set_brightness(if was < 40 { 100 } else { 0 }, hdr);
                std::thread::sleep(BLINK);
                // Whatever happened, it must not stay like that.
                let mut back = m.set_brightness(was, hdr);
                for _ in 0..3 {
                    if back.is_ok() {
                        break;
                    }
                    std::thread::sleep(BLINK);
                    back = m.set_brightness(was, hdr);
                }
                return back.and(shown);
            }
            Job::Toggle if m.status()?.level == Some(Level::Off) => Level::High,
            Job::Level(l) => l,
            _ => Level::Off,
        };
        m.set_level(level, hdr)?;
        if keeps() {
            keep(hdr, level);
        }
        Ok(())
    }

    fn hdr_changed(&mut self, key: u32, on: bool) -> Res<()> {
        if self.hdr.insert(key, on) == Some(on) {
            return Ok(());
        }
        std::thread::sleep(SETTLE);
        if keeps() {
            return self.restore(key);
        }
        // Back in SDR the monitor turns the zones off but not our hold on the backlight,
        // which would leave the screen at full brightness.
        let _lock = os::Lock::acquire()?;
        let m = self.monitor(key)?;
        if !on && m.memory.taken() && m.status()?.level == Some(Level::Off) {
            m.set_level(Level::Off, false)?;
        }
        Ok(())
    }

    /// Applies the kept level. Insists for a while: a monitor that is waking up does not answer.
    fn restore(&mut self, key: u32) -> Res<()> {
        let mut result = Ok(());
        for _ in 0..5 {
            if !keeps() {
                return Ok(());
            }
            result = self.restore_once(key);
            match &result {
                Err(e) if e.code != LOCKED => {
                    self.forget(key);
                    std::thread::sleep(SETTLE);
                }
                _ => break,
            }
        }
        result
    }

    fn restore_once(&mut self, key: u32) -> Res<()> {
        let _lock = os::Lock::acquire()?;
        let m = self.monitor(key)?;
        let hdr = os::is_hdr(key).unwrap_or(false);
        let want = kept(hdr);
        if m.status()?.level == Some(want) { Ok(()) } else { m.set_level(want, hdr) }
    }

    pub fn status(&mut self, key: u32) -> Res<Status> {
        let _lock = os::Lock::acquire()?;
        self.monitor(key)?.status()
    }

    /// For bug reports, always in English. Reads only, and leaves out the serial number.
    pub fn report(&mut self, key: u32, json: bool) -> Res<String> {
        let _lock = os::Lock::acquire()?;
        let r = self.monitor(key)?.report();
        let u = &self.units[&key];
        let some = |v: Option<String>| v.unwrap_or("no answer".into());
        let mut rows: Vec<(String, String)> = vec![
            ("app".into(), env!("CARGO_PKG_VERSION").into()),
            ("system".into(), os::system()),
            ("gpu".into(), u.gpu.into()),
            ("model".into(), format!("{} ({:04X})", self.name(key), u.product)),
            ("firmware".into(), if r.known { "known" } else { "unknown: local dimming locked" }.into()),
            ("panel".into(), some(r.panel)),
            ("hdr".into(), os::is_hdr(key).map_or("unknown", |h| if h { "on" } else { "off" }).into()),
            ("software_in_charge".into(), u.monitor.memory.taken().to_string()),
            ("keep_level".into(), keeps().to_string()),
        ];
        rows.extend(r.codes.into_iter().map(|(c, v)| (format!("vcp_{c:02X}"), some(v.map(|v| format!("{v:04X}"))))));
        rows.extend(r.registers.into_iter().map(|(g, v)| (format!("reg_{:08X}_{g:?}", g.address()), some(v.map(|v| format!("{v:02X}"))))));
        let mut out = String::new();
        if json {
            let body: Vec<_> = rows.iter().map(|(k, v)| format!("{}: {}", quote(k), quote(v))).collect();
            write!(out, "{{\n  {}\n}}", body.join(",\n  ")).unwrap();
        } else {
            rows.iter().for_each(|(k, v)| writeln!(out, "{k}: {v}").unwrap());
        }
        Ok(out.trim_end().into())
    }
}

/// JSON string.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if (c as u32) < 32 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out + "\""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who() {
        let hub = Hub { order: vec![7, 9], ..Hub::default() };
        assert_eq!(hub.targets((0, Job::Restore)), [7, 9]);
        assert_eq!(hub.targets((9, Job::Restore)), [9]);
        assert_eq!(hub.targets((0, Job::Toggle)), [7]);
    }

    #[test]
    fn identify_puts_the_brightness_back() {
        let sim = crate::monitor::tests::Sim::new();
        let monitor = Monitor::new(Box::new(crate::monitor::tests::Sim(sim.0.clone())), os::memory(0xFFFF_0001, false));
        let mut hub = Hub { order: vec![1], ..Hub::default() };
        hub.units.insert(1, Unit { monitor, product: 0x27B2, gpu: "", place: [0; 3] });
        hub.run(1, Job::Identify).unwrap();
        assert_eq!(hub.status(1).unwrap().brightness, 60);
    }

    #[test]
    fn queue() {
        use Job::*;
        assert_eq!(
            compact(vec![(1, Brightness(1)), (1, Contrast(5)), (2, Brightness(9)), (1, Brightness(2)), (1, Refresh), (1, Brightness(3))]),
            [(1, Contrast(5)), (2, Brightness(9)), (1, Refresh), (1, Brightness(3))]
        );
    }
}
