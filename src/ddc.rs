//! DDC/CI frames and the closed list of commands. Nothing outside `Cmd` can reach the monitor.
//! Protocol ported from xiaomi-gpro27i-local-dimming (MIT, see licenses/xiaomi-gpro27i-local-dimming.txt).
use crate::t;

pub const STRENGTH: u32 = 0x2E80_004A;
pub const GLOBAL: u32 = 0x2E80_004B;
pub const ENABLE: u32 = 0x2E80_008C;
pub const GAIN_LO: u32 = 0x2E80_0078;
pub const GAIN_HI: u32 = 0x2E80_0079;
pub const PARAM2: u32 = 0x2E80_003E;
pub const FLOOR1: u32 = 0x2E80_0087;
pub const FLOOR2: u32 = 0x2E80_0049;
/// Bit 2: 0 = global backlight, 1 = local dimming.
pub const BL_MODE: u32 = 0x0000_042C;
pub const SIG_48: u32 = 0x2E80_0048;
pub const SIG_B0: u32 = 0x2E80_00B0;

pub const VCP_BRIGHTNESS: u8 = 0x10;
pub const VCP_CONTRAST: u8 = 0x12;
pub const VCP_INPUT: u8 = 0x60;

const WRITABLE: [u32; 9] = [STRENGTH, ENABLE, GAIN_LO, GAIN_HI, PARAM2, FLOOR1, FLOOR2, GLOBAL, BL_MODE];
const READ_VCP: [u8; 7] = [VCP_BRIGHTNESS, VCP_CONTRAST, VCP_INPUT, 0xC6, 0xC8, 0xC9, 0xFD];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    GetVcp(u8),
    SetVcp(u8, u8),
    PanelId,
    ReadReg(u32),
    /// Address, new value, value read just before.
    WriteReg(u32, u8, u8),
}

/// Bits that local dimming controls in each register; the rest are preserved.
pub fn mask(addr: u32) -> u8 {
    match addr {
        ENABLE => 0x40,
        GAIN_LO => 0xF0,
        GAIN_HI => 0x01,
        PARAM2 => 0x0F,
        BL_MODE => 0x04,
        _ => 0xFF,
    }
}

impl Cmd {
    /// Returns the payload to send, or an error if the command is not allowed.
    pub fn payload(self) -> Result<Vec<u8>, String> {
        let deny = || Err(t!("Command blocked for safety: {self:X?}", "Comando bloqueado por seguridad: {self:X?}"));
        match self {
            Cmd::GetVcp(c) if READ_VCP.contains(&c) => Ok(vec![0x01, c]),
            Cmd::SetVcp(c, v) => match (c, v) {
                (VCP_BRIGHTNESS | VCP_CONTRAST, 0..=100) | (VCP_INPUT, 0x0F..=0x12) => Ok(vec![0x03, c, 0, v]),
                _ => deny(),
            },
            Cmd::PanelId => Ok(vec![0xCC, 0x36]),
            Cmd::ReadReg(a) if WRITABLE.contains(&a) || a == SIG_48 || a == SIG_B0 => {
                let mut p = vec![0xCC, 0xA8];
                p.extend(a.to_be_bytes());
                Ok(p)
            }
            Cmd::WriteReg(a, new, old) => {
                let keep = !mask(a);
                let ok = WRITABLE.contains(&a)
                    && new & keep == old & keep
                    && match a {
                        STRENGTH => new == 0 || new == 0xFF,
                        GLOBAL => new >= 0x10,
                        FLOOR1 | FLOOR2 => new == 0 || new == 0xF5,
                        GAIN_LO => matches!(new & 0xF0, 0 | 0x80 | 0xB0 | 0xF0),
                        GAIN_HI => new & 1 == 0,
                        PARAM2 => matches!(new & 0x0F, 0 | 1 | 6 | 8),
                        _ => true,
                    };
                if !ok {
                    return deny();
                }
                let mut p = vec![0xCC, 0xA7];
                p.extend(a.to_be_bytes());
                p.push(new);
                Ok(p)
            }
            _ => deny(),
        }
    }
}

/// Full frame: 6E 51 80|length data... xor
pub fn frame(payload: &[u8]) -> Vec<u8> {
    let mut f = vec![0x6E, 0x51, 0x80 | payload.len() as u8];
    f.extend_from_slice(payload);
    f.push(f.iter().fold(0, |a, b| a ^ b));
    f
}

/// Data of a valid reply, or None if it is incomplete or corrupt.
pub fn reply(f: &[u8]) -> Option<&[u8]> {
    if f.len() < 4 || f[0] != 0x6E || f[1] & 0x80 == 0 {
        return None;
    }
    let n = (f[1] & 0x7F) as usize;
    if n == 0 || n + 3 > f.len() {
        return None;
    }
    (f[..n + 2].iter().fold(0x50, |a, b| a ^ b) == f[n + 2]).then(|| &f[2..n + 2])
}

pub fn vcp_reply(f: &[u8], code: u8) -> Option<u16> {
    match reply(f)? {
        [0x02, 0x00, c, _, _, _, hi, lo] if *c == code => Some(u16::from_be_bytes([*hi, *lo])),
        _ => None,
    }
}

pub fn reg_reply(f: &[u8]) -> Option<u8> {
    match reply(f)? {
        [v] => Some(*v),
        _ => None,
    }
}

/// Brightness 0-100 to global local-dimming strength, using the table in firmware 1.0.07.
pub fn global_strength(brightness: u8) -> u8 {
    const LUT: [i32; 11] = [0x10, 0x1F, 0x2E, 0x48, 0x60, 0x7A, 0x94, 0xAE, 0xC8, 0xE2, 0xFF];
    let b = brightness.min(100) as usize;
    if b == 100 {
        return 0xFF;
    }
    let (lo, hi) = (LUT[b / 10], LUT[b / 10 + 1]);
    (lo + ((hi - lo) * (b % 10) as i32 + 5) / 10) as u8
}
