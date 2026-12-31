//! One monitor: reading its state and changing it as a journal of small, checked steps.
use crate::fail::{fail, Fail, Res, LOCKED, NO_ANSWER, PARTIAL, REJECTED};
use crate::lang::tr;
use crate::protocol::*;
use crate::t;
use std::time::{Duration, Instant};

/// A way to exchange messages with the monitor. Each graphics driver has its own.
pub trait Link {
    fn send(&mut self, message: &[u8]) -> bool;
    fn receive(&mut self, buffer: &mut [u8]) -> bool;
    fn pause(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
    /// Why `send` keeps failing, when the driver says so.
    fn reason(&self) -> Option<&'static str> {
        None
    }
}

/// Remembers that software, not the monitor's menu, put the zones in charge of the backlight.
pub trait Memory {
    fn taken(&self) -> bool;
    fn remember(&mut self, taken: bool);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    pub brightness: u8,
    pub contrast: u8,
    pub input: u8,
    pub level: Option<Level>,
}

/// Everything a bug report needs, and nothing that identifies the unit.
pub struct Report {
    pub codes: Vec<(u8, Option<u16>)>,
    pub panel: Option<String>,
    pub registers: Vec<(Reg, Option<u8>)>,
    pub known: bool,
}

/// Milliseconds to wait for an answer. The monitor attends once per frame and reading at the wrong
/// moment, early or late, returns noise: the best wait depends on the refresh rate and the driver.
const WAITS: [u64; 7] = [6, 10, 4, 14, 8, 25, 45];

struct Step {
    reg: Reg,
    was: u8,
    to: u8,
}

pub struct Monitor {
    pub link: Box<dyn Link>,
    pub memory: Box<dyn Memory>,
    known: bool,
    /// The monitor's outbox holds something that cannot be mistaken for a register.
    fenced: bool,
    /// Position in `WAITS` of the one that last worked.
    rhythm: usize,
}

fn after(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
}

/// A register answer is a single byte: it does not say which register it is.
fn single(content: &[u8]) -> Option<u8> {
    if let [v] = content { Some(*v) } else { None }
}

impl Monitor {
    pub fn new(link: Box<dyn Link>, memory: Box<dyn Memory>) -> Self {
        Monitor { link, memory, known: false, fenced: false, rhythm: 0 }
    }

    /// Asks once. After a miss, the next question waits a different time.
    fn once<T>(&mut self, r: Request, size: usize, pick: &dyn Fn(&[u8]) -> Option<T>) -> Res<Option<T>> {
        self.fenced = false;
        self.link.pause(2);
        if !self.link.send(&r.message()?) {
            self.link.pause(10);
            return Ok(None);
        }
        // The panel name is long and takes longer to prepare.
        self.link.pause(if size > 16 { 45 } else { WAITS[self.rhythm] });
        // DisplayPort carries at most 16 bytes at a time.
        let mut raw = vec![0; size];
        let whole = raw.chunks_mut(16).all(|part| self.link.receive(part));
        let found = if whole { answer(&raw).and_then(pick) } else { None };
        if found.is_none() && size <= 16 {
            self.rhythm = (self.rhythm + 1) % WAITS.len();
        }
        Ok(found)
    }

    fn silent<T>(&self, what: String) -> Res<T> {
        fail(NO_ANSWER, match self.link.reason() {
            Some(why) => why.to_string(),
            None => t!("The monitor did not answer in time ({what}).", "El monitor no respondió a tiempo ({what})."),
        })
    }

    fn get(&mut self, code: u8, end: Instant) -> Res<u16> {
        while Instant::now() < end {
            if let Some(v) = self.once(Request::Get(code), 11, &|c| value(c, code))? {
                self.fenced = true;
                return Ok(v);
            }
        }
        self.silent(format!("{code:02X}"))
    }

    /// The monitor repeats its last answer if it has not prepared the new one, so an old register
    /// could pass for this one. An ordinary query in between makes any leftover recognisable.
    fn sample(&mut self, reg: Reg, end: Instant) -> Res<u8> {
        while Instant::now() < end {
            if !self.fenced {
                self.get(BRIGHTNESS, end)?;
            }
            if let Some(v) = self.once(Request::Read(reg), 8, &single)? {
                return Ok(v);
            }
        }
        self.silent(format!("{reg:?}"))
    }

    /// Two samples in agreement: the chip returns a wrong value now and then.
    fn read(&mut self, reg: Reg, end: Instant) -> Res<u8> {
        let mut last = None;
        for _ in 0..6 {
            let v = Some(self.sample(reg, end)?);
            if v == last {
                return Ok(v.unwrap_or_default());
            }
            last = v;
        }
        fail(NO_ANSWER, t!("Unstable reads ({reg:?}).", "Lecturas inestables ({reg:?})."))
    }

    fn write(&mut self, reg: Reg, was: u8, to: u8, end: Instant) -> Res<()> {
        let mut kept_other = false;
        while Instant::now() < end {
            self.fenced = false;
            if self.link.send(&Request::Write { reg, was, to }.message()?) {
                self.link.pause(12);
                match self.sample(reg, end) {
                    Ok(v) if v == to => return Ok(()),
                    Ok(_) => kept_other = true,
                    Err(_) if kept_other => break,
                    Err(e) => return Err(e),
                }
            }
            self.link.pause(8);
        }
        fail(REJECTED, t!("The monitor did not accept a change ({reg:?}).", "El monitor no aceptó un cambio ({reg:?})."))
    }

    fn panel(&mut self, end: Instant) -> Res<String> {
        while Instant::now() < end {
            let text = |c: &[u8]| (c.len() > 8).then(|| String::from_utf8_lossy(c).trim_end_matches('\0').to_string());
            if let Some(s) = self.once(Request::Panel, 32, &text)? {
                self.link.pause(15);
                return Ok(s);
            }
            self.link.pause(15);
        }
        self.silent("panel".into())
    }

    /// Registers are only touched on the chip, panel and firmware they were studied on.
    fn recognise(&mut self, end: Instant) -> Res<()> {
        if self.known {
            return Ok(());
        }
        let mut same = true;
        // Short answers first: they also settle how this driver delivers them.
        for (code, expected) in IDENTITY {
            same &= self.get(code, end)? == expected;
        }
        same = same && self.panel(end)?.contains(PANEL);
        for (reg, mask, expected) in [(Reg::MarkA, 0xFF, 0xFF), (Reg::MarkB, 0xFF, 0xFF), (Reg::GainTop, 0x01, 0)] {
            same = same && self.read(reg, end)? & mask == expected;
        }
        if !same {
            return fail(LOCKED, tr("Unknown firmware: local dimming stays locked for safety.", "Firmware no reconocido: el local dimming queda bloqueado por seguridad."));
        }
        self.known = true;
        Ok(())
    }

    fn level(&mut self, end: Instant) -> Res<Option<Level>> {
        let mut found = None;
        for _ in 0..2 {
            let mut raw = [0; 7];
            for (v, r) in raw.iter_mut().zip(Reg::LEVEL) {
                *v = self.sample(r, end)?;
            }
            found = Level::recognise(&raw);
            if found.is_some() {
                break;
            }
        }
        Ok(found)
    }

    pub fn status(&mut self) -> Res<Status> {
        let end = after(6000);
        Ok(Status {
            brightness: self.get(BRIGHTNESS, end)?.min(100) as u8,
            contrast: self.get(CONTRAST, end)?.min(100) as u8,
            input: self.get(INPUT, end)? as u8,
            level: self.level(end)?,
        })
    }

    /// Changes a standard setting and checks it. False: the monitor kept another value.
    fn set(&mut self, code: u8, to: u8) -> Res<bool> {
        let end = after(2500);
        for _ in 0..3 {
            if self.link.send(&Request::Set(code, to).message()?) {
                self.link.pause(60);
                if self.get(code, end)? == to as u16 {
                    return Ok(true);
                }
            }
            self.link.pause(40);
        }
        Ok(false)
    }

    pub fn set_contrast(&mut self, v: u8) -> Res<()> {
        if self.set(CONTRAST, v)? {
            return Ok(());
        }
        fail(REJECTED, tr("The monitor did not accept the contrast.", "El monitor no aceptó el contraste."))
    }

    pub fn set_brightness(&mut self, v: u8, hdr: bool) -> Res<()> {
        if !self.set(BRIGHTNESS, v)? {
            return fail(REJECTED, tr(
                "The monitor did not accept the brightness. Check whether DCR or HDR is on.",
                "El monitor no aceptó el brillo. Revisa si DCR o HDR están activos.",
            ));
        }
        // With the zones in charge by software, the monitor does not pass its brightness on to them.
        if hdr || !self.memory.taken() {
            return Ok(());
        }
        let end = after(3000);
        self.recognise(end)?;
        if self.read(Reg::Driver, end)? & Reg::Driver.bits() != 0 {
            let was = self.sample(Reg::Peak, end)?;
            if was != peak(v) {
                self.write(Reg::Peak, was, peak(v), end)?;
            }
        }
        Ok(())
    }

    /// Not checked: after the switch the monitor may stop listening to this computer.
    pub fn set_input(&mut self, v: u8) -> Res<()> {
        for _ in 0..3 {
            if self.link.send(&Request::Set(INPUT, v).message()?) {
                return Ok(());
            }
            self.link.pause(40);
        }
        self.silent("input".into())
    }

    pub fn set_level(&mut self, level: Level, hdr: bool) -> Res<()> {
        let end = after(9000);
        self.recognise(end)?;
        let taken = self.memory.taken();
        let zones = self.read(Reg::Driver, end)? & Reg::Driver.bits() != 0;
        let taking = level != Level::Off && !zones;
        let returning = level == Level::Off && taken;

        let mut goals: Vec<(Reg, u8)> = Reg::LEVEL.into_iter().zip(level.values()).collect();
        if level != Level::Off && (taking || taken) {
            goals.push((Reg::Peak, if hdr { 0xFF } else { peak(self.get(BRIGHTNESS, end)?.min(100) as u8) }));
        }
        if taking || returning {
            goals.push((Reg::Driver, if taking { Reg::Driver.bits() } else { 0 }));
        }
        if returning {
            goals.push((Reg::Peak, 0xFF)); // as the monitor leaves it when the zones are off
        }
        let mut steps = Vec::new();
        for (reg, goal) in goals {
            let was = self.read(reg, end)?;
            let to = was & !reg.bits() | goal;
            if was != to {
                steps.push(Step { reg, was, to });
            }
        }

        // The minimum light per zone is the safety net against a dark screen: when it is going to be
        // raised, that comes first; when it is going to be removed, that comes last.
        let raises = steps.iter().any(|s| s.reg == Reg::FloorA && s.to != 0);
        let net_first = !taking && (raises || level == Level::Off);
        steps.sort_by_key(|s| match (s.reg, net_first) {
            (Reg::FloorA | Reg::FloorB, true) => 0,
            (Reg::Strength | Reg::Enable, true) => 1,
            (Reg::Driver, true) => 3,
            (Reg::Peak, true) if returning => 4, // once it no longer has any effect
            (_, true) => 2,
            (Reg::Driver, false) => 1,
            (Reg::Strength | Reg::Enable, false) => 2,
            (Reg::FloorA | Reg::FloorB, false) => 3,
            (_, false) => 0,
        });

        for (i, s) in steps.iter().enumerate() {
            let Err(e) = self.write(s.reg, s.was, s.to, end.min(after(1500))) else { continue };
            if self.undo(&steps[..=i]) {
                return fail(e.code, t!("{e} The previous level was restored.", "{e} Se restauró el nivel anterior."));
            }
            if taking {
                self.memory.remember(true);
            }
            return fail(PARTIAL, t!("{e} It could not be fully restored: turn the monitor off and on.", "{e} No se pudo restaurar del todo: apaga y enciende el monitor."));
        }
        if taking || returning {
            self.memory.remember(taking);
        }
        Ok(())
    }

    /// Goes back through the journal, last step first.
    fn undo(&mut self, done: &[Step]) -> bool {
        done.iter().rev().fold(true, |all, s| {
            let end = after(900);
            let back = (|| {
                let now = self.sample(s.reg, end)?;
                let to = now & !s.reg.bits() | s.was & s.reg.bits();
                if now == to { Ok::<_, Fail>(()) } else { self.write(s.reg, now, to, end) }
            })();
            back.is_ok() && all
        })
    }

    /// Read only.
    pub fn report(&mut self) -> Report {
        let end = after(8000);
        let codes = IDENTITY.iter().map(|i| i.0).chain([BRIGHTNESS, CONTRAST, INPUT]);
        Report {
            codes: codes.map(|c| (c, self.get(c, end.min(after(700))).ok())).collect(),
            panel: self.panel(end.min(after(900))).ok(),
            registers: Reg::LEVEL.into_iter().chain([Reg::Peak, Reg::Driver, Reg::MarkA, Reg::MarkB])
                .map(|r| (r, self.sample(r, end.min(after(700))).ok())).collect(),
            known: self.recognise(after(3000)).is_ok(),
        }
    }
}

#[cfg(any(test, feature = "demo"))]
pub mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    /// Simulated monitor: answers like the real one, and can lose or repeat messages.
    #[derive(Clone)]
    pub struct Unit {
        pub codes: HashMap<u8, u16>,
        pub regs: HashMap<u32, u8>,
        pub outbox: Vec<u8>,
        pub writes: Vec<u32>,
        pub broken: Option<Reg>,
        pub lose_every: usize,
        /// Keeps offering its last answer, even when it lost the new question.
        pub repeats: bool,
        pub locked_brightness: bool,
        pub went_dark: bool,
        count: usize,
    }

    #[derive(Clone)]
    pub struct Sim(pub Rc<RefCell<Unit>>);

    impl Sim {
        pub fn new() -> Self {
            let regs = [(Reg::Strength, 0), (Reg::Enable, 0x8C), (Reg::Gain, 3), (Reg::GainTop, 0x24), (Reg::Threshold, 0x80), (Reg::FloorA, 0xF5),
                (Reg::FloorB, 0xF5), (Reg::Peak, 0xFF), (Reg::Driver, 0xF3), (Reg::MarkA, 0xFF), (Reg::MarkB, 0xFF)];
            Sim(Rc::new(RefCell::new(Unit {
                codes: IDENTITY.into_iter().chain([(BRIGHTNESS, 60), (CONTRAST, 80), (INPUT, 0x0F)]).collect(),
                regs: regs.into_iter().map(|(r, v)| (r.address(), v)).collect(),
                outbox: vec![],
                writes: vec![],
                broken: None,
                lose_every: 0,
                repeats: false,
                locked_brightness: false,
                went_dark: false,
                count: 0,
            })))
        }
        pub fn reg(&self, r: Reg) -> u8 {
            self.0.borrow().regs[&r.address()]
        }
    }

    impl Unit {
        fn say(&mut self, content: &[u8]) {
            self.outbox = vec![0x6E, 0x80 | content.len() as u8];
            self.outbox.extend(content);
            self.outbox.push(checksum_of(&self.outbox));
        }
    }
    fn checksum_of(b: &[u8]) -> u8 {
        b.iter().fold(0x50, |a, b| a ^ b)
    }

    impl Link for Sim {
        fn pause(&mut self, _: u64) {}
        fn send(&mut self, m: &[u8]) -> bool {
            assert!(m[..2] == [0x6E, 0x51] && m[2] as usize == 0x80 + m.len() - 4 && m.iter().fold(0, |a, b| a ^ b) == 0, "{m:X?}");
            let mut u = self.0.borrow_mut();
            u.count += 1;
            if u.lose_every > 0 && u.count % u.lose_every == 0 {
                return true;
            }
            match m[3..m.len() - 1] {
                [1, c] => {
                    let [h, l] = u.codes[&c].to_be_bytes();
                    u.say(&[2, 0, c, 0, 0, 100, h, l]);
                }
                [3, c, 0, v] => {
                    if !(u.locked_brightness && c == BRIGHTNESS) {
                        u.codes.insert(c, v as u16);
                    }
                }
                [0xCC, 0x36] => u.say(b"MST9U5_PanelCMIM236HGJ_L21\0"),
                [0xCC, 0xA8, a, b, c, d] => {
                    let v = u.regs[&u32::from_be_bytes([a, b, c, d])];
                    u.say(&[v]);
                }
                [0xCC, 0xA7, a, b, c, d, v] => {
                    let r = u32::from_be_bytes([a, b, c, d]);
                    u.writes.push(r);
                    if u.broken.map(Reg::address) != Some(r) {
                        u.regs.insert(r, v);
                    }
                    let g = |x: Reg| u.regs[&x.address()];
                    let engine_ready = g(Reg::Strength) != 0 && g(Reg::Enable) & 0x40 != 0 && g(Reg::Gain) >> 4 != 0 && g(Reg::Driver) & 4 != 0;
                    u.went_dark |= g(Reg::FloorA) == 0 && !engine_ready;
                }
                _ => panic!("unexpected message {m:X?}"),
            }
            true
        }
        fn receive(&mut self, b: &mut [u8]) -> bool {
            let mut u = self.0.borrow_mut();
            b.fill(0);
            let n = b.len().min(u.outbox.len());
            b[..n].copy_from_slice(&u.outbox[..n]);
            if !u.repeats || u.outbox.len() > 16 {
                u.outbox.drain(..n);
            }
            true
        }
    }

    pub struct Flag(pub Rc<RefCell<bool>>);
    impl Memory for Flag {
        fn taken(&self) -> bool { *self.0.borrow() }
        fn remember(&mut self, t: bool) { *self.0.borrow_mut() = t }
    }

    pub fn setup() -> (Monitor, Sim, Rc<RefCell<bool>>) {
        let (sim, flag) = (Sim::new(), Rc::new(RefCell::new(false)));
        (Monitor::new(Box::new(sim.clone()), Box::new(Flag(flag.clone()))), sim, flag)
    }

    #[test]
    fn every_level_change_and_exact_return() {
        for (lose_every, repeats) in [(0, false), (7, false), (0, true), (7, true)] {
            for (a, b) in Level::ALL.into_iter().flat_map(|a| Level::ALL.map(|b| (a, b))) {
                let (mut m, sim, flag) = setup();
                sim.0.borrow_mut().lose_every = lose_every;
                sim.0.borrow_mut().repeats = repeats;
                let start = sim.0.borrow().regs.clone();
                m.set_level(a, false).unwrap();
                m.set_level(b, false).unwrap();
                assert_eq!(m.status().unwrap().level, Some(b), "{a:?}->{b:?}");
                assert_eq!(sim.reg(Reg::Driver) & 4 != 0, b != Level::Off);
                assert!(!sim.0.borrow().went_dark, "{a:?}->{b:?} went through a dark state");
                m.set_level(Level::Off, false).unwrap();
                assert_eq!(start, sim.0.borrow().regs);
                assert!(!*flag.borrow());
            }
        }
    }

    #[test]
    fn menu_level_is_left_in_charge() {
        let (mut m, sim, flag) = setup();
        sim.0.borrow_mut().regs.insert(Reg::Driver.address(), 0xF7);
        for l in [Level::High, Level::Low, Level::Off] {
            m.set_level(l, false).unwrap();
            assert_eq!((sim.reg(Reg::Driver), sim.reg(Reg::Peak), *flag.borrow()), (0xF7, 0xFF, false));
        }
    }

    #[test]
    fn failure_halfway_restores_everything() {
        let jobs: Vec<_> = [Reg::Enable, Reg::Gain, Reg::FloorA, Reg::FloorB, Reg::Driver].into_iter().map(|broken| {
            std::thread::spawn(move || {
                let (mut m, sim, flag) = setup();
                let start = sim.0.borrow().regs.clone();
                sim.0.borrow_mut().broken = Some(broken);
                let e = m.set_level(Level::High, false).unwrap_err();
                assert!(e.code == REJECTED && e.text.contains("was restored"), "{broken:?}: {e}");
                assert!(start == sim.0.borrow().regs && !*flag.borrow());
            })
        }).collect();
        jobs.into_iter().for_each(|j| j.join().unwrap());
    }

    #[test]
    fn unknown_firmware_never_writes() {
        for change in [|u: &mut Unit| u.codes.insert(0xC8, 0x1234).map(|_| ()), |u: &mut Unit| u.regs.insert(Reg::MarkB.address(), 7).map(|_| ())] {
            let (mut m, sim, _) = setup();
            change(&mut sim.0.borrow_mut());
            assert_eq!(m.set_level(Level::High, false).unwrap_err().code, LOCKED);
            assert!(sim.0.borrow().writes.is_empty() && !m.report().known);
        }
    }

    #[test]
    fn brightness_contrast_and_input() {
        let (mut m, sim, _) = setup();
        m.set_brightness(35, false).unwrap();
        m.set_contrast(70).unwrap();
        m.set_input(0x11).unwrap();
        let s = m.status().unwrap();
        assert_eq!((s.brightness, s.contrast, s.input, sim.reg(Reg::Peak)), (35, 70, 0x11, 0xFF));
        m.set_level(Level::High, false).unwrap();
        m.set_brightness(20, false).unwrap();
        assert_eq!(sim.reg(Reg::Peak), 46);
        m.set_brightness(90, true).unwrap();
        assert_eq!(sim.reg(Reg::Peak), 46);
        sim.0.borrow_mut().locked_brightness = true;
        assert!(m.set_brightness(50, false).unwrap_err().text.contains("DCR"));
        assert!(m.report().known);
    }

    #[test]
    fn requests_off_the_list_are_rejected() {
        let w = |reg, was, to| Request::Write { reg, was, to };
        for r in [Request::Set(4, 1), Request::Set(0xFB, 0), Request::Set(BRIGHTNESS, 101), Request::Set(INPUT, 0x13), Request::Get(0xFB), Request::Get(0x04),
            w(Reg::MarkA, 0, 0xFF), w(Reg::Peak, 0xFF, 0), w(Reg::Driver, 0xF3, 0), w(Reg::Gain, 0x03, 0x43), w(Reg::Threshold, 0x80, 0x81 ^ 0x40)] {
            assert_eq!(r.message().unwrap_err().code, LOCKED, "{r:?}");
        }
        assert_eq!(Request::Get(0x10).message().unwrap(), [0x6E, 0x51, 0x82, 1, 0x10, 0xAC]);
        assert_eq!(answer(&[0x6E, 0x88, 2, 0, 0xC8, 1, 0, 0, 0x56, 5, 0x2E]).and_then(|c| value(c, 0xC8)), Some(0x5605));
        for bad in [&[0x6E, 0x88, 2, 0, 0xC8, 1, 0, 0, 0x56, 5, 0x2F][..], &[0x6E, 0x88, 2], &[0x6E], &[], &[0x6E, 0x80, 0xBE]] {
            assert_eq!(answer(bad), None);
        }
        assert_eq!((peak(0), peak(55), peak(100), peak(255)), (16, 135, 255, 255));
        let edid = |p: [u8; 2]| edid_product(&[0, 255, 255, 255, 255, 255, 255, 0, 0x61, 0xA9, p[0], p[1]]);
        assert_eq!((edid([0xB2, 0x27]), edid([0x15, 0xB0]), edid([1, 2]), edid_product(&[0; 4])), (Some(0x27B2), Some(0xB015), None, None));
    }
}
