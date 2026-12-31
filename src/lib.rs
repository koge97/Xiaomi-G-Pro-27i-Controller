//! The engine as a library for the Mac app, which is written in Swift. Empty on other systems.
#![cfg(target_os = "macos")]
#![allow(dead_code)]

mod cli;
mod fail;
mod ffi;
mod hub;
mod lang;
#[path = "mac.rs"]
mod os;
mod monitor;
mod protocol;
mod unix;
