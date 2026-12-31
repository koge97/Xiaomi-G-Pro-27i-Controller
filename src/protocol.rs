//! What can be said to the monitor. `Request` is the only way to build a message, and it refuses
//! anything outside a short list. Registers and values come from the monitor's own firmware:
//! see docs/firmware/FIRMWARE.md, section 3, and docs/firmware/PC-COMMANDS.md.
use crate::fail::{fail, Res, LOCKED};
use crate::t;

pub const BRIGHTNESS: u8 = 0x10;
pub const CONTRAST: u8 = 0x12;
pub const INPUT: u8 = 0x60;

/// Monitors this program knows, by the product code in their EDID.
pub struct Model {
    pub product: u16,
    pub name: &'static str,
}
pub const MODELS: [Model; 2] =
    [Model { product: 0x27B2, name: "Xiaomi G Pro 27i" }, Model { product: 0xB015, name: "Redmi G Pro 27" }];

pub fn model(product: u16) -> Option<&'static Model> {
    MODELS.iter().find(|m| m.product == product)
}

/// Product code of an EDID, if it belongs to a known Xiaomi ("XMI") monitor.
pub fn edid_product(edid: &[u8]) -> Option<u16> {
    let head = edid.get(..12)?;
    let product = u16::from_le_bytes([head[10], head[11]]);
    (head[..8] == [0, 255, 255, 255, 255, 255, 255, 0] && head[8..10] == [0x61, 0xA9] && model(product).is_some()).then_some(product)
}

/// Answers that identify the chip and firmware this program was written for.
pub const IDENTITY: [(u8, u16); 4] = [(0xC9, 0), (0xC8, 0x5605), (0xC6, 0x45CC), (0xFD, 0x0074)];
pub const PANEL: &str = "MST9U5_PanelCMIM236HGJ_L21";

/// Backlight engine registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reg {
    Strength,
    Enable,
    Gain,
    GainTop,
    Threshold,
    FloorA,
    FloorB,
    /// Brightness ceiling of the zones.
    Peak,
    /// Who drives the backlight: the global dimmer or the zones.
    Driver,
    /// Constant in the known firmware. Read only, to recognise it.
    MarkA,
    MarkB,
}

impl Reg {
    pub const LEVEL: [Reg; 7] = [Reg::Strength, Reg::Enable, Reg::Gain, Reg::GainTop, Reg::Threshold, Reg::FloorA, Reg::FloorB];

    pub fn address(self) -> u32 {
        match self {
            Reg::Driver => 0x042C,
            Reg::Threshold => 0x2E80_003E,
            Reg::MarkA => 0x2E80_0048,
            Reg::FloorB => 0x2E80_0049,
            Reg::Strength => 0x2E80_004A,
            Reg::Peak => 0x2E80_004B,
            Reg::Gain => 0x2E80_0078,
            Reg::GainTop => 0x2E80_0079,
            Reg::FloorA => 0x2E80_0087,
            Reg::Enable => 0x2E80_008C,
            Reg::MarkB => 0x2E80_00B0,
        }
    }

    /// Bits this program may change. The others belong to something else.
    pub fn bits(self) -> u8 {
        match self {
            Reg::Driver => 0x04,
            Reg::Threshold => 0x0F,
            Reg::Gain => 0xF0,
            Reg::GainTop => 0x01,
            Reg::Enable => 0x40,
            Reg::MarkA | Reg::MarkB => 0,
            _ => 0xFF,
        }
    }

    /// Values the monitor's own firmware uses, looking only at `bits`.
    fn accepts(self, v: u8) -> bool {
        match self {
            Reg::Strength => matches!(v, 0 | 0xFF),
            Reg::Enable | Reg::Driver => true,
            Reg::Gain => matches!(v, 0 | 0x80 | 0xB0 | 0xF0),
            Reg::GainTop => v == 0,
            Reg::Threshold => matches!(v, 0 | 1 | 6 | 8),
            Reg::FloorA | Reg::FloorB => matches!(v, 0 | 0xF5),
            Reg::Peak => v >= 0x10,
            Reg::MarkA | Reg::MarkB => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Off,
    Low,
    Medium,
    High,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Off, Level::Low, Level::Medium, Level::High];

    pub fn from_index(i: i32) -> Level {
        Level::ALL[i.clamp(0, 3) as usize]
    }

    /// Value of each register in `Reg::LEVEL`.
    pub fn values(self) -> [u8; 7] {
        match self {
            Level::Off => [0x00, 0x00, 0x00, 0, 0, 0xF5, 0xF5],
            Level::Low => [0xFF, 0x40, 0x80, 0, 1, 0xF5, 0xF5],
            Level::Medium => [0xFF, 0x40, 0xB0, 0, 6, 0x00, 0x00],
            Level::High => [0xFF, 0x40, 0xF0, 0, 8, 0x00, 0x00],
        }
    }

    /// None: a mix that is none of the four levels.
    pub fn recognise(raw: &[u8; 7]) -> Option<Level> {
        Level::ALL.into_iter().find(|l| Reg::LEVEL.iter().zip(raw).zip(l.values()).all(|((r, v), want)| v & r.bits() == want))
    }
}

/// Zone ceiling for a brightness of 0-100: the firmware's table (0x3acd06), interpolated.
pub fn peak(brightness: u8) -> u8 {
    const EVERY_TEN: [u16; 11] = [16, 31, 46, 72, 96, 122, 148, 174, 200, 226, 255];
    let (ten, rest) = (brightness.min(100) as usize / 10, brightness.min(100) as u16 % 10);
    let from = EVERY_TEN[ten];
    let to = EVERY_TEN[(ten + 1).min(10)];
    (from + ((to - from) * rest + 5) / 10) as u8
}

#[derive(Clone, Copy, Debug)]
pub enum Request {
    Get(u8),
    Set(u8, u8),
    Panel,
    Read(Reg),
    /// `was`: the value just read, whose foreign bits must stay as they are.
    Write { reg: Reg, was: u8, to: u8 },
}

impl Request {
    /// Full message on the wire: address, sender, length, content and checksum.
    pub fn message(self) -> Res<Vec<u8>> {
        let allowed = match self {
            Request::Get(c) => matches!(c, BRIGHTNESS | CONTRAST | INPUT) || IDENTITY.iter().any(|i| i.0 == c),
            Request::Set(BRIGHTNESS | CONTRAST, v) => v <= 100,
            Request::Set(INPUT, v) => (0x0F..=0x12).contains(&v),
            Request::Set(..) => false,
            Request::Panel | Request::Read(_) => true,
            Request::Write { reg, was, to } => (was ^ to) & !reg.bits() == 0 && reg.accepts(to & reg.bits()),
        };
        if !allowed {
            return fail(LOCKED, t!("Command blocked for safety: {self:X?}", "Comando bloqueado por seguridad: {self:X?}"));
        }
        let mut m = vec![0x6E, 0x51, 0];
        match self {
            Request::Get(c) => m.extend([0x01, c]),
            Request::Set(c, v) => m.extend([0x03, c, 0, v]),
            Request::Panel => m.extend([0xCC, 0x36]),
            Request::Read(r) => {
                m.extend([0xCC, 0xA8]);
                m.extend(r.address().to_be_bytes());
            }
            Request::Write { reg, to, .. } => {
                m.extend([0xCC, 0xA7]);
                m.extend(reg.address().to_be_bytes());
                m.push(to);
            }
        }
        m[2] = 0x80 + (m.len() - 3) as u8;
        m.push(checksum(0, &m));
        Ok(m)
    }
}

fn checksum(seed: u8, bytes: &[u8]) -> u8 {
    bytes.iter().fold(seed, |sum, b| sum ^ b)
}

/// Content of an answer, or None if it is missing, cut short or damaged.
pub fn answer(raw: &[u8]) -> Option<&[u8]> {
    let [0x6E, length, rest @ ..] = raw else { return None };
    let n = (length & 0x7F) as usize;
    let (content, sum) = (rest.get(..n)?, *rest.get(n)?);
    (length & 0x80 != 0 && n > 0 && checksum(0x50, &raw[..n + 2]) == sum).then_some(content)
}

/// Current value in the answer to `Get(code)`.
pub fn value(content: &[u8], code: u8) -> Option<u16> {
    match *content {
        [2, 0, c, _, _, _, high, low] if c == code => Some(u16::from_be_bytes([high, low])),
        _ => None,
    }
}
