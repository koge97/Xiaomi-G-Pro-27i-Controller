//! What the Swift side calls. Texts go as UTF-8 JSON and are returned to `xc_free`.
use crate::fail::{fail, Fail, Res, NOT_FOUND};
use crate::hub::{self, quote, Hub, Job};
use crate::protocol::Level;
use crate::{cli, lang, os};
use std::ffi::{c_char, CString};
use std::sync::Mutex;

struct Shared(Option<Hub>);
// Only used behind the mutex, one call at a time.
unsafe impl Send for Shared {}
static HUB: Mutex<Shared> = Mutex::new(Shared(None));

fn with<T>(f: impl FnOnce(&mut Hub) -> T) -> T {
    let mut shared = HUB.lock().unwrap_or_else(|e| e.into_inner());
    f(shared.0.get_or_insert_with(|| {
        lang::load();
        Hub::default()
    }))
}

fn text(s: String) -> *mut c_char {
    CString::new(s.replace('\0', "")).unwrap_or_default().into_raw()
}

fn failure(e: &Fail) -> String {
    format!("{{\"error\": {}, \"code\": {}}}", quote(&e.text), e.code)
}

/// # Safety
/// `s` must come from this library.
#[no_mangle]
pub unsafe extern "C" fn xc_free(s: *mut c_char) {
    if !s.is_null() {
        drop(CString::from_raw(s));
    }
}

/// The command line, with the program's own arguments.
#[no_mangle]
pub extern "C" fn xc_cli() -> i32 {
    lang::load();
    cli::main(&std::env::args().skip(1).collect::<Vec<_>>())
}

/// All the monitors, and the one chosen: another if that one does not answer.
fn state(hub: &mut Hub, key: u32) -> Res<String> {
    hub.scan()?;
    let key = hub.resolve(key);
    let (mut rows, mut answered, mut problem) = (vec![], vec![], None);
    for k in hub.order.clone() {
        let s = match hub.status(k) {
            Ok(s) => {
                answered.push(k);
                Some(s)
            }
            Err(e) => {
                hub.forget(k);
                if problem.is_none() || k == key {
                    problem = Some(e);
                }
                None
            }
        };
        let hdr = os::is_hdr(k).map_or("null".into(), |h| h.to_string());
        let level = s.as_ref().and_then(|s| s.level).map_or("null".into(), |l| (l as i32).to_string());
        let (b, c, i) = s.as_ref().map_or((0, 0, 0), |s| (s.brightness, s.contrast, s.input));
        rows.push(format!(
            "{{\"key\": {k}, \"name\": {}, \"answers\": {}, \"brightness\": {b}, \"contrast\": {c}, \"input\": {i}, \"level\": {level}, \"hdr\": {hdr}}}",
            quote(hub.name(k)), s.is_some()
        ));
    }
    let shown = if answered.contains(&key) { Some(key) } else { answered.first().copied() };
    match (shown, problem) {
        (Some(key), _) => Ok(format!("{{\"monitors\": [{}], \"key\": {key}}}", rows.join(", "))),
        (None, Some(e)) => Err(e),
        (None, None) => fail(NOT_FOUND, lang::tr("Xiaomi G Pro 27i not found.", "No se encontró el Xiaomi G Pro 27i.")),
    }
}

/// Everything there is to show about the monitors. Takes a moment: not for the main thread.
#[no_mangle]
pub extern "C" fn xc_state(key: u32) -> *mut c_char {
    text(with(|h| state(h, key).unwrap_or_else(|e| failure(&e))))
}

/// Does one thing. Null if it went well. Restoring (8) with key 0 is for all the monitors.
#[no_mangle]
pub extern "C" fn xc_run(key: u32, job: u32, value: u32) -> *mut c_char {
    let on = value != 0;
    let job = match job {
        1 => Job::Brightness(value.min(100) as u8),
        2 => Job::Contrast(value.min(100) as u8),
        3 => Job::Level(Level::from_index(value as i32)),
        4 => Job::Toggle,
        5 => Job::Input(value as u8),
        6 => Job::Hdr(on),
        7 => Job::HdrSeen(on),
        8 => Job::Restore,
        9 => Job::Identify,
        _ => Job::Refresh,
    };
    with(|h| {
        if job == Job::Restore {
            if let Err(e) = h.scan() {
                return text(failure(&e));
            }
        }
        // One that fails does not leave the others out.
        let failed = h.targets((key, job)).into_iter().filter_map(|k| h.run(k, job).err()).last();
        failed.map_or(std::ptr::null_mut(), |e| text(failure(&e)))
    })
}

/// 1 on, 0 off, -1 unknown. Does not talk to the monitor.
#[no_mangle]
pub extern "C" fn xc_hdr(key: u32) -> i32 {
    os::is_hdr(key).map_or(-1, |h| h as i32)
}

#[no_mangle]
pub extern "C" fn xc_report(key: u32) -> *mut c_char {
    text(with(|h| {
        let key = h.resolve(key);
        h.report(key, false).unwrap_or_else(|e| e.text)
    }))
}

#[no_mangle]
pub extern "C" fn xc_keeps() -> bool {
    hub::keeps()
}

/// `now`: the current level, or -1.
#[no_mangle]
pub extern "C" fn xc_set_keeps(on: bool, hdr: bool, now: i32) {
    if on && now >= 0 {
        hub::start_keeping(hdr, Level::from_index(now));
    }
    hub::set_keeps(on);
}

#[no_mangle]
pub extern "C" fn xc_kept(hdr: bool) -> i32 {
    hub::kept(hdr) as i32
}

#[no_mangle]
pub extern "C" fn xc_keep(hdr: bool, level: i32) {
    hub::keep(hdr, Level::from_index(level));
}

/// The menu bar panel drives all the monitors at once, unless told otherwise.
#[no_mangle]
pub extern "C" fn xc_panel_all() -> bool {
    os::read_setting("PanelAll") != Some(0)
}

#[no_mangle]
pub extern "C" fn xc_set_panel_all(on: bool) {
    os::write_setting("PanelAll", on as u32);
}

/// 0 same as the system, 1 English, 2 Spanish.
#[no_mangle]
pub extern "C" fn xc_language() -> i32 {
    lang::setting()
}

#[no_mangle]
pub extern "C" fn xc_set_language(v: u32) {
    os::write_setting("Language", v);
    lang::load();
}

#[no_mangle]
pub extern "C" fn xc_spanish() -> bool {
    lang::load();
    lang::es()
}
