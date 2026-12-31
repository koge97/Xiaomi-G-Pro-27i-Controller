//! Errors: a text for people and a code for scripts.
use std::fmt;

pub const USAGE: u8 = 2;
pub const NOT_FOUND: u8 = 10;
pub const NO_ANSWER: u8 = 11;
pub const REJECTED: u8 = 12;
pub const LOCKED: u8 = 13;
pub const PARTIAL: u8 = 14;
#[cfg_attr(windows, allow(dead_code))]
pub const NO_ACCESS: u8 = 15;

#[derive(Clone, Debug)]
pub struct Fail {
    pub code: u8,
    pub text: String,
}

pub type Res<T> = Result<T, Fail>;

pub fn fail<T>(code: u8, text: impl Into<String>) -> Res<T> {
    Err(Fail { code, text: text.into() })
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text)
    }
}
impl From<String> for Fail {
    fn from(text: String) -> Self {
        Fail { code: 1, text }
    }
}
impl From<&str> for Fail {
    fn from(text: &str) -> Self {
        text.to_string().into()
    }
}
