//! Operations on the monitor: reads, verified changes and rollback.
use crate::{lang::tr, t};
use crate::ddc::*;
use std::time::{Duration, Instant};

pub trait Bus {
    fn write(&mut self, payload: &[u8]) -> bool;
    fn read(&mut self, buf: &mut [u8]) -> bool;
    fn sleep(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

/// Remembers whether this app (or xiaomi-ld) turned local dimming on while the monitor's menu says Off.
pub trait Handoff {
    fn active(&self) -> bool;
    fn set(&mut self, on: bool);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimming {
    Off,
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    pub brightness: u8,
    pub contrast: u8,
    pub input: u8,
    /// None: a combination of registers that matches no level.
    pub dimming: Option<Dimming>,
}

const ADDRS: [u32; 9] = [STRENGTH, ENABLE, GAIN_LO, GAIN_HI, PARAM2, FLOOR1, FLOOR2, GLOBAL, BL_MODE];
const PANEL: &str = "MST9U5_PanelCMIM236HGJ_L21";

pub struct Engine<B: Bus, H: Handoff> {
    pub bus: B,
    pub handoff: H,
    pub hdr: Box<dyn Fn() -> bool>,
    verified: bool,
    need_prime: bool,
    replays: bool,
}

type Res<T> = Result<T, String>;

fn within(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
}

pub fn decode(r: &[u8]) -> Option<Dimming> {
    let (gain, p2) = ((r[3] & 1) << 4 | r[2] >> 4, r[4] & 0x0F);
    match (r[0], r[1] & 0x40 != 0, gain, p2, r[5], r[6]) {
        (0x00, false, 0, 0, 0xF5, 0xF5) => Some(Dimming::Off),
        (0xFF, true, 8, 1, 0xF5, 0xF5) => Some(Dimming::Low),
        (0xFF, true, 11, 6, 0, 0) => Some(Dimming::Medium),
        (0xFF, true, 15, 8, 0, 0) => Some(Dimming::High),
        _ => None,
    }
}

impl<B: Bus, H: Handoff> Engine<B, H> {
    pub fn new(bus: B, handoff: H, hdr: Box<dyn Fn() -> bool>) -> Self {
        Self { bus, handoff, hdr, verified: false, need_prime: true, replays: false }
    }

    fn send(&mut self, c: Cmd) -> Res<bool> {
        let ok = self.bus.write(&c.payload()?);
        if !ok {
            self.need_prime = true;
        }
        Ok(ok)
    }

    pub fn get_vcp(&mut self, code: u8, until: Instant) -> Res<u16> {
        let mut n = 0;
        while Instant::now() < until {
            if self.send(Cmd::GetVcp(code))? {
                self.bus.sleep(if n < 4 { 25 } else { 45 });
                let mut b = [0u8; 11];
                if self.bus.read(&mut b) {
                    if let Some(v) = vcp_reply(&b, code) {
                        self.need_prime = false;
                        self.bus.sleep(5);
                        return Ok(v);
                    }
                }
            }
            n += 1;
            self.bus.sleep(10);
        }
        self.need_prime = true;
        Err(t!("The monitor did not answer in time (code {code:02X}).", "El monitor no respondió a tiempo (código {code:02X})."))
    }

    /// The monitor may repeat its last reply. Before reading a register, make sure
    /// the buffer does not already hold something that looks like a register reply.
    fn prepare(&mut self, until: Instant) -> Res<()> {
        if !self.need_prime && !self.replays {
            let mut b = [0u8; 8];
            if self.bus.read(&mut b) {
                if reg_reply(&b).is_none() {
                    return Ok(());
                }
                self.replays = true;
            }
        }
        self.get_vcp(VCP_BRIGHTNESS, until).map(|_| ())
    }

    fn read_reg(&mut self, addr: u32, until: Instant) -> Res<u8> {
        let mut n = 0;
        while Instant::now() < until {
            self.prepare(until)?;
            if self.send(Cmd::ReadReg(addr))? {
                self.bus.sleep(if n < 4 { 6 } else { 20 });
                let mut b = [0u8; 8];
                if !self.bus.read(&mut b) {
                    self.need_prime = true;
                } else if let Some(v) = reg_reply(&b) {
                    return Ok(v);
                }
            }
            n += 1;
            self.bus.sleep(4);
        }
        self.need_prime = true;
        Err(t!("The monitor did not answer in time (register {addr:X}).", "El monitor no respondió a tiempo (registro {addr:X})."))
    }

    /// Two equal reads in a row: discards the chip's occasional false reads.
    fn read_reg_sure(&mut self, addr: u32, until: Instant) -> Res<u8> {
        let mut prev = self.read_reg(addr, until)?;
        for _ in 0..4 {
            let cur = self.read_reg(addr, until)?;
            if cur == prev {
                return Ok(cur);
            }
            prev = cur;
        }
        Err(t!("Unstable reads from register {addr:X}.", "Lecturas inestables en el registro {addr:X}."))
    }

    fn write_reg(&mut self, addr: u32, new: u8, old: u8, until: Instant) -> Res<()> {
        let until = until.min(within(1500));
        while Instant::now() < until {
            if self.send(Cmd::WriteReg(addr, new, old))? {
                self.bus.sleep(12);
                if self.read_reg(addr, until)? == new {
                    return Ok(());
                }
            }
            self.bus.sleep(6);
        }
        Err(t!("The monitor did not accept the change to register {addr:X}.", "El monitor no aceptó el cambio en el registro {addr:X}."))
    }

    fn panel_id(&mut self, until: Instant) -> Res<String> {
        while Instant::now() < until {
            if self.send(Cmd::PanelId)? {
                self.bus.sleep(45);
                // Over DisplayPort the reply arrives in 16-byte blocks.
                let mut b = [0u8; 32];
                let (a, c) = b.split_at_mut(16);
                if self.bus.read(a) && self.bus.read(c) {
                    if let Some(s) = reply(&b) {
                        self.need_prime = true;
                        self.bus.sleep(15);
                        return Ok(String::from_utf8_lossy(s).trim_end_matches('\0').into());
                    }
                }
            }
            self.bus.sleep(15);
        }
        self.need_prime = true;
        Err(tr("The monitor did not answer when identifying the panel.", "El monitor no respondió al identificar el panel.").into())
    }

    /// Writing registers requires a known panel, chip and firmware.
    fn verify(&mut self, until: Instant) -> Res<()> {
        if self.verified {
            return Ok(());
        }
        // Short codes go first: the first complete reply settles the read address,
        // and the panel's reply arrives split in two blocks.
        let mut ok = true;
        for (code, want) in [(0xC9, 0), (0xC8, 0x5605), (0xC6, 0x45CC), (0xFD, 0x0074)] {
            ok &= self.get_vcp(code, until)? == want;
        }
        ok &= self.panel_id(until)?.contains(PANEL);
        ok &= self.read_reg_sure(SIG_48, until)? == 0xFF
            && self.read_reg_sure(SIG_B0, until)? == 0xFF
            && self.read_reg_sure(GAIN_HI, until)? & 1 == 0;
        if !ok {
            return Err(tr("Unknown firmware: local dimming stays locked for safety.", "Firmware no reconocido: el local dimming queda bloqueado por seguridad.").into());
        }
        self.verified = true;
        Ok(())
    }

    fn read_ld(&mut self, until: Instant) -> Res<[u8; 7]> {
        let mut r = [0; 7];
        for _ in 0..2 {
            for (v, a) in r.iter_mut().zip(ADDRS) {
                *v = self.read_reg(a, until)?;
            }
            if decode(&r).is_some() {
                break;
            }
        }
        Ok(r)
    }

    pub fn status(&mut self) -> Res<Status> {
        let until = within(6000);
        Ok(Status {
            brightness: self.get_vcp(VCP_BRIGHTNESS, until)?.min(100) as u8,
            contrast: self.get_vcp(VCP_CONTRAST, until)?.min(100) as u8,
            input: self.get_vcp(VCP_INPUT, until)? as u8,
            dimming: decode(&self.read_ld(until)?),
        })
    }

    fn set_vcp(&mut self, code: u8, value: u8) -> Res<()> {
        let until = within(2500);
        for _ in 0..3 {
            if self.send(Cmd::SetVcp(code, value))? {
                self.bus.sleep(60);
                if self.get_vcp(code, until)? == value as u16 {
                    return Ok(());
                }
            }
            self.bus.sleep(40);
        }
        Err(String::new())
    }

    pub fn set_contrast(&mut self, v: u8) -> Res<()> {
        self.set_vcp(VCP_CONTRAST, v).map_err(|e| or(e, tr("The monitor did not accept the contrast.", "El monitor no aceptó el contraste.")))
    }

    pub fn set_brightness(&mut self, v: u8) -> Res<()> {
        self.set_vcp(VCP_BRIGHTNESS, v)
            .map_err(|e| or(e, tr("The monitor did not accept the brightness. Check whether DCR or HDR is on.", "El monitor no aceptó el brillo. Revisa si DCR o HDR están activos.")))?;
        // With local dimming turned on by software, the real brightness lives in another register.
        if self.handoff.active() && !(self.hdr)() {
            let until = within(3000);
            self.verify(until)?;
            if self.read_reg_sure(BL_MODE, until)? & 4 != 0 {
                let old = self.read_reg(GLOBAL, until)?;
                let new = global_strength(v);
                if old != new {
                    self.write_reg(GLOBAL, new, old, until)?;
                }
            }
        }
        Ok(())
    }

    /// Not verified: after switching inputs the monitor may stop answering this PC.
    pub fn set_input(&mut self, v: u8) -> Res<()> {
        for _ in 0..3 {
            if self.send(Cmd::SetVcp(VCP_INPUT, v))? {
                return Ok(());
            }
            self.bus.sleep(40);
        }
        Err(tr("The input change could not be sent.", "No se pudo enviar el cambio de entrada.").into())
    }

    pub fn set_dimming(&mut self, target: Dimming) -> Res<()> {
        let until = within(9000);
        self.verify(until)?;
        let (strength, on, gain, p2, floor) = match target {
            Dimming::Off => (0x00, 0x00, 0x00, 0, 0xF5),
            Dimming::Low => (0xFF, 0x40, 0x80, 1, 0xF5),
            Dimming::Medium => (0xFF, 0x40, 0xB0, 6, 0x00),
            Dimming::High => (0xFF, 0x40, 0xF0, 8, 0x00),
        };
        let mut old = [0u8; 9];
        for i in 0..9 {
            old[i] = self.read_reg_sure(ADDRS[i], until)?;
        }
        let want = [strength, on, gain, 0, p2, floor, floor];
        let mut new = old;
        for i in 0..7 {
            let m = mask(ADDRS[i]);
            new[i] = old[i] & !m | want[i];
        }

        let spi = old[8] & 4 != 0;
        let handoff = self.handoff.active();
        let (mut enter, mut exit) = (false, false);
        if target != Dimming::Off {
            if !spi || handoff {
                new[7] = if (self.hdr)() {
                    0xFF
                } else {
                    global_strength(self.get_vcp(VCP_BRIGHTNESS, until)?.min(100) as u8)
                };
            }
            if !spi {
                new[8] = old[8] | 4;
                enter = true;
            }
        } else if handoff {
            new[8] = old[8] & !4;
            exit = true;
        }

        // Staged order, so the screen neither goes dark nor flashes:
        // each stage is verified before moving on to the next.
        let raising = target == Dimming::Off || (floor == 0xF5 && (old[5] != floor || old[6] != floor));
        let stages: &[&[usize]] =
            if raising { &[&[5, 6], &[1, 0], &[7, 2, 3, 4], &[8]] } else { &[&[7, 2, 3, 4], &[8], &[0, 1], &[5, 6]] };
        // Going from Low with global backlight to on also needs the turn-on order.
        let stages: &[&[usize]] = if enter { &[&[7, 2, 3, 4], &[8], &[0, 1], &[5, 6]] } else { stages };

        let mut touched = Vec::new();
        for &i in stages.iter().copied().flatten() {
            if old[i] == new[i] {
                continue;
            }
            touched.push(i);
            if let Err(e) = self.write_reg(ADDRS[i], new[i], old[i], until) {
                let back = self.rollback(&touched, &old);
                if enter && !back && touched.contains(&8) {
                    self.handoff.set(true);
                }
                return Err(if back {
                    t!("{e} The previous level was restored.", "{e} Se restauró el nivel anterior.")
                } else {
                    t!("{e} It could not be fully restored: turn the monitor off and on.", "{e} No se pudo restaurar del todo: apaga y enciende el monitor.")
                });
            }
        }
        if enter {
            self.handoff.set(true);
        } else if exit {
            self.handoff.set(false);
        }
        Ok(())
    }

    fn rollback(&mut self, touched: &[usize], old: &[u8; 9]) -> bool {
        let mut all = true;
        for &i in touched.iter().rev() {
            let until = within(700);
            let m = mask(ADDRS[i]);
            let ok = self.read_reg(ADDRS[i], until).and_then(|cur| {
                let back = cur & !m | old[i] & m;
                if cur == back { Ok(()) } else { self.write_reg(ADDRS[i], back, cur, until) }
            });
            all &= ok.is_ok();
        }
        all
    }
}

fn or(e: String, text: &str) -> String {
    if e.is_empty() { text.into() } else { e }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Simulated monitor: answers like the real one and can lose writes.
    struct Fake {
        vcp: HashMap<u8, u16>,
        reg: HashMap<u32, u8>,
        out: Vec<u8>,
        log: Vec<Vec<u8>>,
        dead: Option<u32>,
        drop_every: usize,
        n: usize,
        dcr: bool,
        dark: bool,
    }
    impl Fake {
        fn new() -> Self {
            let vcp = [(0x10, 60), (0x12, 80), (0x60, 0x0F), (0xC6, 0x45CC), (0xC8, 0x5605), (0xC9, 0), (0xFD, 0x74)];
            let reg = [(STRENGTH, 0), (ENABLE, 0x8C), (GAIN_LO, 3), (GAIN_HI, 0x24), (PARAM2, 0x80), (FLOOR1, 0xF5),
                (FLOOR2, 0xF5), (GLOBAL, 0xFF), (BL_MODE, 0xF3), (SIG_48, 0xFF), (SIG_B0, 0xFF)];
            Fake { vcp: vcp.into(), reg: reg.into(), out: vec![], log: vec![], dead: None, drop_every: 0, n: 0, dcr: false, dark: false }
        }
        fn answer(&mut self, d: &[u8]) {
            let mut f = vec![0x6E, 0x80 | d.len() as u8];
            f.extend(d);
            f.push(f.iter().fold(0x50, |a, b| a ^ b));
            self.out = f;
        }
    }
    impl Bus for Fake {
        fn sleep(&mut self, _: u64) {}
        fn write(&mut self, p: &[u8]) -> bool {
            self.log.push(p.to_vec());
            self.n += 1;
            if self.drop_every > 0 && self.n % self.drop_every == 0 {
                return true; // the monitor silently lost it
            }
            match *p {
                [1, c] => {
                    let [h, l] = self.vcp[&c].to_be_bytes();
                    self.answer(&[2, 0, c, 0, 0, 100, h, l]);
                }
                [3, c, 0, v] => {
                    if !(self.dcr && c == 0x10) {
                        self.vcp.insert(c, v as u16);
                    }
                }
                [0xCC, 0x36] => self.answer(b"MST9U5_PanelCMIM236HGJ_L21\0"),
                [0xCC, 0xA8, a, b, c, d] => {
                    let v = self.reg[&u32::from_be_bytes([a, b, c, d])];
                    self.answer(&[v]);
                }
                [0xCC, 0xA7, a, b, c, d, v] => {
                    let r = u32::from_be_bytes([a, b, c, d]);
                    if self.dead != Some(r) {
                        self.reg.insert(r, v);
                    }
                    let g = |x| self.reg[&x];
                    self.dark |= g(FLOOR1) == 0 && (g(STRENGTH) == 0 || g(ENABLE) & 0x40 == 0 || g(GAIN_LO) >> 4 == 0 || g(BL_MODE) & 4 == 0);
                }
                _ => panic!("unexpected command {p:X?}"),
            }
            true
        }
        fn read(&mut self, b: &mut [u8]) -> bool {
            b.fill(0);
            let n = b.len().min(self.out.len());
            b[..n].copy_from_slice(&self.out[..n]);
            self.out.drain(..n);
            true
        }
    }
    struct Flag(bool);
    impl Handoff for Flag {
        fn active(&self) -> bool { self.0 }
        fn set(&mut self, on: bool) { self.0 = on }
    }
    fn engine() -> Engine<Fake, Flag> { Engine::new(Fake::new(), Flag(false), Box::new(|| false)) }

    #[test]
    fn every_level_change_and_exact_return() {
        use Dimming::*;
        for drop_every in [0, 7] {
            for a in [Off, Low, Medium, High] {
                for b in [Off, Low, Medium, High] {
                    let mut e = engine();
                    e.bus.drop_every = drop_every;
                    let start = e.bus.reg.clone();
                    e.set_dimming(a).unwrap();
                    e.set_dimming(b).unwrap();
                    assert_eq!(e.status().unwrap().dimming, Some(b), "{a:?}->{b:?}");
                    assert_eq!(e.bus.reg[&BL_MODE] & 4 != 0, b != Off);
                    assert!(!e.bus.dark, "{a:?}->{b:?} went through a dark state");
                    e.set_dimming(Off).unwrap();
                    let mut end = e.bus.reg.clone();
                    end.insert(GLOBAL, start[&GLOBAL]); // no effect while local dimming is off
                    assert_eq!(start, end);
                    assert!(!e.handoff.0);
                }
            }
        }
    }

    #[test]
    fn failure_halfway_restores_everything() {
        let mut threads = Vec::new();
        for dead in [ENABLE, GAIN_LO, FLOOR1, FLOOR2, BL_MODE] {
            threads.push(std::thread::spawn(move || {
                let mut e = engine();
                let start = e.bus.reg.clone();
                e.bus.dead = Some(dead);
                assert!(e.set_dimming(Dimming::High).unwrap_err().contains("was restored"), "{dead:X}");
                assert_eq!(e.bus.reg, start);
                assert!(!e.handoff.0);
            }));
        }
        threads.into_iter().for_each(|t| t.join().unwrap());
    }

    #[test]
    fn unknown_firmware_never_writes() {
        let mut e = engine();
        e.bus.vcp.insert(0xC8, 0x1234);
        assert!(e.set_dimming(Dimming::High).is_err());
        assert!(e.bus.log.iter().all(|p| p[0] == 1 || p[1] != 0xA7));
    }

    #[test]
    fn brightness_contrast_and_input() {
        let mut e = engine();
        e.set_brightness(35).unwrap();
        e.set_contrast(70).unwrap();
        e.set_input(0x11).unwrap();
        let s = e.status().unwrap();
        assert_eq!((s.brightness, s.contrast, s.input), (35, 70, 0x11));
        assert_eq!(e.bus.reg[&GLOBAL], 0xFF);
        e.set_dimming(Dimming::High).unwrap();
        e.set_brightness(20).unwrap();
        assert_eq!(e.bus.reg[&GLOBAL], 0x2E);
        e.bus.dcr = true;
        assert!(e.set_brightness(90).unwrap_err().contains("DCR"));
    }

    #[test]
    fn commands_off_the_list_are_rejected() {
        for c in [Cmd::SetVcp(0x04, 1), Cmd::SetVcp(0xFB, 0), Cmd::SetVcp(0x10, 101), Cmd::SetVcp(0x60, 0x13),
            Cmd::GetVcp(0xFB), Cmd::ReadReg(0x1234), Cmd::WriteReg(0x1234, 0, 0), Cmd::WriteReg(GLOBAL, 0, 0xFF),
            Cmd::WriteReg(BL_MODE, 0x00, 0xF3), Cmd::WriteReg(GAIN_LO, 0x43, 0x03)] {
            assert!(c.payload().is_err(), "{c:X?}");
        }
        assert_eq!(frame(&[1, 0x10]), [0x6E, 0x51, 0x82, 1, 0x10, 0xAC]);
        assert_eq!(vcp_reply(&[0x6E, 0x88, 2, 0, 0xC8, 1, 0, 0, 0x56, 5, 0x2E], 0xC8), Some(0x5605));
        assert_eq!((global_strength(0), global_strength(55), global_strength(100)), (0x10, 0x87, 0xFF));
    }
}
