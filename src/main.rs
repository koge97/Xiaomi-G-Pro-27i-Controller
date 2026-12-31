#![windows_subsystem = "windows"]
#![cfg_attr(not(windows), allow(dead_code))]

mod cli;
mod fail;
mod hub;
mod lang;
mod monitor;
mod protocol;

/// What each system does its own way.
#[cfg_attr(windows, path = "win.rs")]
#[cfg_attr(target_os = "macos", path = "mac.rs")]
#[cfg_attr(all(unix, not(target_os = "macos")), path = "linux.rs")]
mod os;
#[cfg(unix)]
mod unix;

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod display;
#[cfg(windows)]
mod flyout;
#[cfg(all(target_os = "linux", feature = "gnome"))]
mod gnome;
#[cfg(windows)]
mod gpu;
#[cfg(windows)]
mod hotkeys;
#[cfg(windows)]
mod shell;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    lang::load();
    #[cfg(windows)]
    {
        let tray_only = args == ["--tray"] || args == ["--bandeja"];
        if args.is_empty() || tray_only {
            if let Err(e) = app::run(tray_only) {
                eprintln!("{e}");
                std::process::exit(1);
            }
            return;
        }
        os::attach_console();
    }
    #[cfg(all(target_os = "linux", feature = "gnome"))]
    if args.is_empty() || args == ["--tray"] || args == ["--bandeja"] {
        std::process::exit(gnome::run(!args.is_empty()));
    }
    std::process::exit(cli::main(&args));
}
