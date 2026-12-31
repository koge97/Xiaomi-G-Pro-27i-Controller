#![windows_subsystem = "windows"]
slint::include_modules!();

mod ddc;
mod engine;
mod flyout;
mod hotkeys;
mod lang;
mod shell;
mod win;

use engine::{Dimming, Engine, Status};
use hotkeys::Action;
use lang::tr;
use slint::{CloseRequestResponse, ComponentHandle, Global, Model, ModelRc, Timer, TimerMode, Weak};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;
use std::time::Duration;
use win::{BusLock, HandoffFile, Nvidia};

type Link = Engine<Nvidia, HandoffFile>;

/// Level and its name on the command line (English, Spanish).
const LEVELS: [(Dimming, &str, &str); 4] = [
    (Dimming::Off, "off", "off"),
    (Dimming::Low, "low", "bajo"),
    (Dimming::Medium, "medium", "medio"),
    (Dimming::High, "high", "alto"),
];
const INPUTS: [(u8, &str); 4] = [(0x0F, "dp1"), (0x10, "dp2"), (0x11, "hdmi1"), (0x12, "hdmi2")];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Job {
    Refresh,
    Brightness(u8),
    Contrast(u8),
    Dimming(Dimming),
    Input(u8),
    Hdr(bool),
    /// HDR changed, through this app or elsewhere (Win+Alt+B, a game...).
    HdrSeen(bool),
}

/// Work for a specific monitor. Monitor 0: the first one found.
type Task = (u32, Job);

/// Time the monitor takes to answer again after switching between SDR and HDR.
const SETTLE: Duration = Duration::from_millis(2500);

/// Open connections and what must be remembered about each monitor.
#[derive(Default)]
struct Hub {
    order: Vec<u32>,
    links: HashMap<u32, Link>,
    hdr: HashMap<u32, bool>,
    sdr_level: HashMap<u32, Dimming>,
}

impl Hub {
    /// Updates the list of connected monitors.
    fn scan(&mut self) -> Result<(), String> {
        let found = Nvidia::all().inspect_err(|_| {
            self.order.clear();
            self.links.clear();
        })?;
        self.order = found.iter().map(|m| m.key).collect();
        let only = found.len() == 1;
        let mut old = std::mem::take(&mut self.links);
        for m in found {
            let key = m.key;
            let mut link = match old.remove(&key) {
                Some(l) if l.bus.same_port(&m) => l,
                _ => Engine::new(m, HandoffFile { key, only }, Box::new(move || is_hdr(key))),
            };
            link.handoff.only = only;
            self.links.insert(key, link);
        }
        Ok(())
    }

    fn resolve(&self, key: u32) -> u32 {
        if self.order.contains(&key) { key } else { self.order.first().copied().unwrap_or(key) }
    }

    fn link(&mut self, key: u32) -> Result<&mut Link, String> {
        if !self.links.contains_key(&key) {
            self.scan()?;
        }
        self.links.get_mut(&key).ok_or(tr("That monitor is no longer connected.", "Ese monitor ya no está conectado.").into())
    }

    fn run(&mut self, key: u32, job: Job) -> Result<(), String> {
        match job {
            Job::Hdr(on) => {
                win::set_hdr(key, on)?;
                return self.hdr_changed(key, on);
            }
            Job::HdrSeen(on) => return self.hdr_changed(key, on),
            Job::Refresh => return Ok(()),
            _ => {}
        }
        let _lock = BusLock::acquire()?;
        let m = self.link(key)?;
        match job {
            Job::Brightness(v) => m.set_brightness(v),
            Job::Contrast(v) => m.set_contrast(v),
            Job::Dimming(d) => m.set_dimming(d),
            Job::Input(i) => m.set_input(i),
            _ => Ok(()),
        }
    }

    fn hdr_changed(&mut self, key: u32, on: bool) -> Result<(), String> {
        if self.hdr.insert(key, on) == Some(on) {
            return Ok(());
        }
        std::thread::sleep(SETTLE);
        self.auto_dimming(key, on)
    }

    /// With the option on: High in HDR and, back in SDR, the previous level.
    fn auto_dimming(&mut self, key: u32, hdr: bool) -> Result<(), String> {
        if !shell::auto_dimming() {
            return Ok(());
        }
        let level = auto_level(hdr, self.sdr_level.get(&key).copied());
        let mut r = self.run(key, Job::Dimming(level));
        if r.is_err() {
            std::thread::sleep(SETTLE);
            r = self.run(key, Job::Dimming(level));
        }
        r
    }

    fn status(&mut self, key: u32) -> Result<Status, String> {
        let _lock = BusLock::acquire()?;
        let s = self.link(key)?.status()?;
        if let (false, Some(d)) = (is_hdr(key), s.dimming) {
            self.sdr_level.insert(key, d);
        }
        Ok(s)
    }
}

/// State of every monitor, for the flyout that shows them all. None: no answer.
fn read_all(hub: &mut Hub, selected: u32, status: &Result<Status, String>) -> Vec<Option<Status>> {
    let order = hub.order.clone();
    order.iter().map(|&k| if k == selected { status.as_ref().ok().copied() } else { hub.status(k).ok() }).collect()
}

fn dimming_index(d: Option<Dimming>) -> i32 {
    LEVELS.iter().position(|l| Some(l.0) == d).map_or(-1, |i| i as i32)
}

/// Level shared by every monitor that answered, or -1 if they differ.
fn common_dimming(all: &[Option<Status>]) -> i32 {
    let mut levels = all.iter().flatten().map(|s| dimming_index(s.dimming));
    let first = levels.next().unwrap_or(-1);
    if levels.all(|l| l == first) { first } else { -1 }
}

fn is_hdr(key: u32) -> bool {
    win::screen(key).is_some_and(|s| s.hdr)
}

fn auto_level(hdr: bool, before: Option<Dimming>) -> Dimming {
    if hdr { Dimming::High } else { before.unwrap_or(Dimming::Off) }
}

/// Of several queued changes of the same kind for one monitor, only the last matters.
fn compact(tasks: Vec<Task>) -> Vec<Task> {
    let kind = |t: &Task| (t.0, std::mem::discriminant(&t.1));
    (0..tasks.len()).filter(|&i| !tasks[i + 1..].iter().any(|t| kind(t) == kind(&tasks[i]))).map(|i| tasks[i]).collect()
}

/// Reports when HDR changes on any Xiaomi, whoever changed it.
fn watch_hdr(send: impl Fn(Task)) {
    let mut last: HashMap<u32, bool> = HashMap::new();
    loop {
        for s in win::screens() {
            if last.insert(s.key, s.hdr).unwrap_or(false) != s.hdr {
                send((s.key, Job::HdrSeen(s.hdr)));
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Goes up with every change made in the interface. A read started earlier must not overwrite it.
static EDITS: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static ON_ACTION: RefCell<Option<Box<dyn Fn(Action)>>> = const { RefCell::new(None) };
}

/// Monitor chosen in the interface.
static SELECTED: AtomicU32 = AtomicU32::new(0);
/// Monitors in display order.
static KEYS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Applies the same thing to the state of the window and of the flyout.
#[derive(Clone)]
struct Views(Weak<App>, Weak<Flyout>, Weak<Tray>);

impl Views {
    fn each(&self, f: impl Fn(&Monitor)) {
        if let Some(a) = self.0.upgrade() {
            f(&a.global::<Monitor>());
        }
        if let Some(p) = self.1.upgrade() {
            f(&p.global::<Monitor>());
        }
    }
    fn post(&self, f: impl FnOnce(&Views) + Send + 'static) {
        let v = self.clone();
        let _ = slint::invoke_from_event_loop(move || f(&v));
    }
}

fn worker(rx: Receiver<Task>, views: Views) {
    let mut hub = Hub::default();
    while let Ok(first) = rx.recv() {
        views.post(|v| v.each(|m| m.set_busy(true)));
        let jobs = compact(std::iter::once(first).chain(rx.try_iter()).collect());
        let edits = EDITS.load(SeqCst);
        let mut error = String::new();
        let mut switched = false;
        let scan = hub.scan();
        for (key, job) in jobs {
            match hub.run(hub.resolve(key), job) {
                Ok(()) => switched |= matches!(job, Job::Input(_)),
                Err(e) => error = e,
            }
        }
        if switched {
            std::thread::sleep(Duration::from_secs(3));
        }
        let selected = hub.resolve(SELECTED.load(SeqCst));
        let status = scan.and_then(|_| hub.status(selected));
        if let Err(e) = &status {
            hub.links.remove(&selected);
            if error.is_empty() {
                error = e.clone();
            }
        }
        let screen = win::screen(selected);
        let all = read_all(&mut hub, selected, &status);
        let levels: Vec<f32> = all.iter().map(|s| s.map_or(-1.0, |s| s.brightness as f32)).collect();
        let all_dimming = common_dimming(&all);
        let order = hub.order.clone();
        views.post(move |v| {
            let motion = shell::animations();
            v.each(|m| m.set_motion(motion));
            let fresh = EDITS.load(SeqCst) == edits;
            if fresh {
                SELECTED.store(selected, SeqCst);
                *KEYS.lock().unwrap() = order.clone();
            }
            v.each(|m| {
                m.set_busy(false);
                m.set_error(error.as_str().into());
                if fresh {
                    let names: Vec<_> = (1..=order.len()).map(|i| format!("Monitor {i}").into()).collect();
                    m.set_names(names.as_slice().into());
                    // Replacing the list recreates the sliders: only do it if something changed.
                    if m.get_levels().iter().ne(levels.iter().copied()) {
                        m.set_levels(levels.as_slice().into());
                    }
                    m.set_all_dimming(all_dimming);
                    let known: Vec<f32> = levels.iter().copied().filter(|v| *v >= 0.0).collect();
                    m.set_all_level((known.iter().sum::<f32>() / known.len().max(1) as f32).round());
                    m.set_selected(order.iter().position(|k| *k == selected).unwrap_or(0) as i32);
                    m.set_connected(status.is_ok());
                    m.set_hdr(screen.as_ref().is_some_and(|s| s.hdr));
                    m.set_hdr_supported(screen.as_ref().is_some_and(|s| s.hdr_supported));
                }
                if let (Ok(s), true) = (&status, fresh) {
                    m.set_brightness(s.brightness as f32);
                    m.set_contrast(s.contrast as f32);
                    m.set_source(s.input as i32);
                    m.set_dimming(dimming_index(s.dimming));
                }
            });
            if let Some(t) = v.2.upgrade() {
                t.set_tip(match &status {
                    Ok(s) => t!("Xiaomi G Pro 27i\nBrightness {}% · Contrast {}%", "Xiaomi G Pro 27i\nBrillo {} % · Contraste {} %", s.brightness, s.contrast).into(),
                    Err(_) => tr("Xiaomi G Pro 27i\nNot connected", "Xiaomi G Pro 27i\nSin conexión").into(),
                });
            }
        });
    }
}

const HELP: &str = "Usage: control-xiaomi [command]
  (no command)           opens the window and leaves the icon in the tray
  --tray                 tray icon only
  status                 shows the current values
  brightness 0-100
  contrast 0-100
  local off|low|medium|high
  input dp1|dp2|hdmi1|hdmi2
  hdr on|off
With several Xiaomi monitors, prefix \"monitor N\" (1 = leftmost):
  control-xiaomi monitor 2 brightness 60
Commands also work in Spanish: estado, brillo, contraste, entrada...";

const HELP_ES: &str = "Uso: control-xiaomi [orden]
  (sin orden)            abre la ventana y deja el icono en la bandeja
  --bandeja              solo el icono de la bandeja
  estado                 muestra los valores actuales
  brillo 0-100
  contraste 0-100
  local off|bajo|medio|alto
  entrada dp1|dp2|hdmi1|hdmi2
  hdr on|off
Con varios Xiaomi, antepone \"monitor N\" (1 = el de más a la izquierda):
  control-xiaomi monitor 2 brillo 60
Las órdenes también funcionan en inglés: status, brightness, contrast, input...";

fn parse(args: &[String]) -> Option<Job> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let percent = |v: &str| v.parse().ok().filter(|v| *v <= 100);
    match args[..] {
        ["status" | "estado"] => Some(Job::Refresh),
        ["brightness" | "brillo", v] => percent(v).map(Job::Brightness),
        ["contrast" | "contraste", v] => percent(v).map(Job::Contrast),
        ["local", v] => LEVELS.iter().find(|l| l.1 == v || l.2 == v).map(|l| Job::Dimming(l.0)),
        ["hdr", "on"] => Some(Job::Hdr(true)),
        ["hdr", "off"] => Some(Job::Hdr(false)),
        ["input" | "entrada", v] => INPUTS.iter().find(|i| i.1 == v).map(|i| Job::Input(i.0)),
        _ => None,
    }
}

/// The reply uses the language of the command. None: the words are the same in both.
fn spanish(args: &[String]) -> Option<bool> {
    args.iter().find_map(|a| match a.as_str() {
        "status" | "brightness" | "contrast" | "input" | "low" | "medium" | "high" | "--help" => Some(false),
        "estado" | "brillo" | "contraste" | "entrada" | "bajo" | "medio" | "alto" | "--ayuda" => Some(true),
        _ => None,
    })
}

fn cli(args: &[String]) -> Result<(), String> {
    if let Some(es) = spanish(args) {
        lang::set(es);
    }
    let help = tr(HELP, HELP_ES);
    if matches!(args, [a] if a == "--help" || a == "--ayuda") {
        println!("{help}");
        return Ok(());
    }
    let (n, args) = match args {
        [m, n, rest @ ..] if m == "monitor" => (n.parse().ok().filter(|n| *n > 0).ok_or(help)?, rest),
        _ => (1usize, args),
    };
    let job = parse(args).ok_or(help)?;
    let mut hub = Hub::default();
    hub.scan()?;
    let total = hub.order.len();
    let key = *hub.order.get(n - 1).ok_or_else(|| t!("Only {total} Xiaomi connected.", "Solo hay {total} Xiaomi conectado(s)."))?;
    if let Job::Hdr(on) = job {
        // If the app is running, it takes care of automatic local dimming.
        win::set_hdr(key, on)?;
        std::thread::sleep(SETTLE);
    } else {
        hub.run(key, job)?;
    }
    if matches!(job, Job::Input(_)) {
        println!("{}", tr("Input change sent.", "Cambio de entrada enviado."));
        return Ok(());
    }
    let s = hub.status(key)?;
    let level = LEVELS.iter().find(|l| Some(l.0) == s.dimming).map_or(tr("unknown", "no reconocido"), |l| tr(l.1, l.2));
    let input = INPUTS.iter().find(|i| i.0 == s.input).map_or(tr("unknown", "desconocida"), |i| i.1);
    let hdr = if is_hdr(key) { "HDR" } else { "SDR" };
    if total > 1 {
        print!("{}", t!("monitor {n} of {total} | ", "monitor {n} de {total} | "));
    }
    println!("{}", t!(
        "brightness {} | contrast {} | local dimming {level} | input {input} | {hdr}",
        "brillo {} | contraste {} | local dimming {level} | entrada {input} | {hdr}",
        s.brightness,
        s.contrast
    ));
    Ok(())
}

fn show_window(a: &App) {
    let _ = a.show();
    finish_window(a.as_weak(), 100);
}

/// At startup the window takes a moment to exist: retry until it does.
fn finish_window(a: Weak<App>, tries: u32) {
    let Some(app) = a.upgrade() else { return };
    if shell::hwnd(app.window()).is_some() {
        app.set_mica(flyout::mica(app.window()));
        shell::set_icon(app.window());
        shell::to_front(app.window());
    } else if tries > 0 {
        Timer::single_shot(Duration::from_millis(10), move || finish_window(a, tries - 1));
    }
}

fn run_action(a: Action, m: &Monitor, flyout: &flyout::Controller) {
    if a == Action::Panel {
        if flyout.toggle() {
            m.invoke_refresh();
        }
        return;
    }
    if !m.get_connected() {
        return m.invoke_refresh();
    }
    let step = |d: f32| (m.get_brightness().round() + d).clamp(0.0, 100.0) as i32;
    match a {
        Action::BrightnessUp => m.invoke_set_brightness(step(10.0)),
        Action::BrightnessDown => m.invoke_set_brightness(step(-10.0)),
        Action::Hdr => m.invoke_set_hdr(!m.get_hdr() as i32),
        Action::DimmingToggle => m.invoke_set_dimming(if m.get_dimming() == 0 { 3 } else { 0 }),
        Action::DimmingNext => m.invoke_set_dimming((m.get_dimming() + 1) % 4),
        Action::Input(i) if i != m.get_source() => m.invoke_set_input(i),
        _ => {}
    }
}

/// Shortcuts page: shows, records and clears combinations.
struct Shortcuts {
    app: Weak<App>,
    keys: hotkeys::Hotkeys,
    list: RefCell<Vec<Option<u32>>>,
    timer: Timer,
}

impl Shortcuts {
    /// Registers the saved shortcuts and updates the page.
    fn apply(&self) {
        let list = self.list.borrow().clone();
        let ok = self.keys.apply(list.clone());
        let Some(app) = self.app.upgrade() else { return };
        let rows: Vec<HotkeyRow> = hotkeys::ACTIONS.iter().zip(&list).zip(ok).map(|((a, c), ok)| HotkeyRow {
            title: tr(a.2, a.3).into(),
            combo: c.map(hotkeys::name).unwrap_or_default().into(),
            taken: !ok,
        }).collect();
        let h = app.global::<Hotkeys>();
        h.set_rows(rows.as_slice().into());
        h.set_recording(-1);
    }
    fn set(&self, i: usize, c: Option<u32>) {
        let mut list = self.list.borrow_mut();
        hotkeys::assign(&mut list, i, c);
        for (k, c) in list.iter().enumerate() {
            hotkeys::save(k, *c);
        }
    }
    fn record(self: &Rc<Self>, i: usize) {
        let Some(app) = self.app.upgrade() else { return };
        self.keys.apply(vec![]); // so current shortcuts do not fire while recording
        app.global::<Hotkeys>().set_recording(i as i32);
        let me = Rc::downgrade(self);
        self.timer.start(TimerMode::Repeated, Duration::from_millis(15), move || {
            let Some(me) = me.upgrade() else { return };
            // Only listens to the keyboard while this window is in front.
            let front = me.app.upgrade().is_some_and(|a| shell::is_front(a.window()));
            let c = if front { hotkeys::pressed() } else { None };
            if c.is_some() {
                me.set(i, c);
            }
            if c.is_some() || !front || hotkeys::escape_down() {
                me.timer.stop();
                me.apply();
            }
        });
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tray_only = args == ["--tray"] || args == ["--bandeja"];
    lang::load();
    if !args.is_empty() && !tray_only {
        win::attach_console();
        if let Err(e) = cli(&args) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    // Single instance: the second one only asks the first to show its window.
    let Some(instance) = shell::Instance::first(!tray_only) else { return Ok(()) };

    let app = App::new()?;
    let panel = Flyout::new()?;
    let tray = Tray::new()?;
    let flyout = flyout::Controller::new(&panel);
    let (tx, rx) = channel();
    let views = Views(app.as_weak(), panel.as_weak(), tray.as_weak());
    let v = views.clone();
    std::thread::spawn(move || worker(rx, v));
    let t = tx.clone();
    std::thread::spawn(move || {
        watch_hdr(move |task| {
            let _ = t.send(task);
        })
    });
    let send_to = move |key: u32, j: Job| {
        let _ = tx.send((key, j));
    };
    let t = send_to.clone();
    let send = move |j: Job| t(SELECTED.load(SeqCst), j);

    let bind = |m: Monitor| {
        // Shows the change in both windows at once and sends it to the monitor.
        let change = |apply: fn(&Monitor, i32), job: fn(i32) -> Job| {
            let (v, s) = (views.clone(), send.clone());
            move |x: i32| {
                EDITS.fetch_add(1, SeqCst);
                v.each(|m| apply(m, x));
                s(job(x));
            }
        };
        let (v, t) = (views.clone(), send_to.clone());
        m.on_set_level(move |i, x| {
            EDITS.fetch_add(1, SeqCst);
            let Some(k) = KEYS.lock().unwrap().get(i as usize).copied() else { return };
            v.each(|m| {
                m.get_levels().set_row_data(i as usize, x as f32);
                if m.get_selected() == i {
                    m.set_brightness(x as f32);
                }
            });
            t(k, Job::Brightness(x.clamp(0, 100) as u8));
        });
        let (v, t) = (views.clone(), send_to.clone());
        m.on_set_all(move |x| {
            EDITS.fetch_add(1, SeqCst);
            let keys = KEYS.lock().unwrap().clone();
            v.each(|m| {
                m.set_levels(ModelRc::from(vec![x as f32; keys.len()].as_slice()));
                m.set_all_level(x as f32);
                m.set_brightness(x as f32);
            });
            for k in keys {
                t(k, Job::Brightness(x.clamp(0, 100) as u8));
            }
        });
        let (v, t) = (views.clone(), send_to.clone());
        m.on_choose_all_dimming(move |x| {
            EDITS.fetch_add(1, SeqCst);
            let keys = KEYS.lock().unwrap().clone();
            v.each(|m| {
                m.set_dimming(x);
                m.set_all_dimming(x);
            });
            for k in keys {
                t(k, Job::Dimming(LEVELS[x.clamp(0, 3) as usize].0));
            }
        });
        m.set_layout(shell::panel_layout());
        let v = views.clone();
        m.on_choose_layout(move |l| {
            shell::write_setting("PanelLayout", l as u32);
            v.each(|m| m.set_layout(shell::panel_layout()));
        });
        m.on_edited(|| {
            EDITS.fetch_add(1, SeqCst);
        });
        m.on_set_brightness(change(|m, x| m.set_brightness(x as f32), |x| Job::Brightness(x.clamp(0, 100) as u8)));
        m.on_set_contrast(change(|m, x| m.set_contrast(x as f32), |x| Job::Contrast(x.clamp(0, 100) as u8)));
        m.on_set_dimming(change(|m, x| {
            m.set_dimming(x);
            if m.get_names().row_count() < 2 {
                m.set_all_dimming(x);
            } else if m.get_all_dimming() != x {
                m.set_all_dimming(-1); // they no longer all match
            }
        }, |x| Job::Dimming(LEVELS[x.clamp(0, 3) as usize].0)));
        m.on_set_input(change(|_, _| (), |x| Job::Input(x as u8)));
        m.on_set_hdr(change(|m, x| m.set_hdr(x != 0), |x| Job::Hdr(x != 0)));
        let (v, s) = (views.clone(), send.clone());
        m.on_select(move |i| {
            if let Some(k) = KEYS.lock().unwrap().get(i as usize) {
                EDITS.fetch_add(1, SeqCst);
                SELECTED.store(*k, SeqCst);
                v.each(|m| m.set_selected(i));
                s(Job::Refresh);
            }
        });
        m.set_motion(shell::animations());
        m.set_auto_dimming(shell::auto_dimming());
        let (v, s) = (views.clone(), send.clone());
        m.on_set_auto_dimming(move |on| {
            shell::write_setting("AutoDimming", on as u32);
            v.each(|m| m.set_auto_dimming(shell::auto_dimming()));
            // If already in HDR, apply it now.
            if on && is_hdr(SELECTED.load(SeqCst)) {
                EDITS.fetch_add(1, SeqCst);
                s(Job::Dimming(Dimming::High));
            }
            s(Job::Refresh);
        });
        let s = send.clone();
        m.on_refresh(move || s(Job::Refresh));
    };
    bind(Monitor::get(&app));
    bind(Monitor::get(&panel));

    let (a, s) = (app.as_weak(), send.clone());
    let open_window = move || {
        if let Some(a) = a.upgrade() {
            show_window(&a);
            s(Job::Refresh);
        }
    };
    app.window().on_close_requested(|| CloseRequestResponse::HideWindow);

    let (f, o) = (flyout.clone(), open_window.clone());
    panel.on_open_window(move || {
        f.close();
        o();
    });
    let f = flyout.clone();
    panel.on_dismiss(move || f.close());

    let (f, s) = (flyout.clone(), send.clone());
    tray.on_pressed(move || {
        if f.toggle() {
            s(Job::Refresh);
        }
    });
    let o = open_window.clone();
    tray.on_open_window(move || o());
    tray.on_quit(|| {
        let _ = slint::quit_event_loop();
    });

    // Shortcuts arrive on their own thread; the action runs on the interface thread.
    ON_ACTION.with(|c| {
        let (a, f) = (app.as_weak(), flyout.clone());
        *c.borrow_mut() = Some(Box::new(move |action| {
            if let Some(a) = a.upgrade() {
                run_action(action, &a.global::<Monitor>(), &f);
            }
        }));
    });
    let keys = hotkeys::Hotkeys::start(|action| {
        let _ = slint::invoke_from_event_loop(move || {
            ON_ACTION.with(|c| {
                if let Some(f) = c.borrow().as_ref() {
                    f(action);
                }
            })
        });
    });
    let shortcuts = Rc::new(Shortcuts {
        app: app.as_weak(),
        keys,
        list: RefCell::new(hotkeys::load()),
        timer: Timer::default(),
    });
    let h = app.global::<Hotkeys>();
    let s = shortcuts.clone();
    h.on_record(move |i| s.record(i as usize));
    let s = shortcuts.clone();
    h.on_clear(move |i| {
        s.set(i as usize, None);
        s.apply();
    });
    let (v, s, k) = (views.clone(), send.clone(), shortcuts.clone());
    let language = move || {
        if let Some(a) = v.0.upgrade() {
            a.global::<Lang>().set_es(lang::es());
            a.global::<Lang>().set_setting(lang::setting());
        }
        if let Some(p) = v.1.upgrade() {
            p.global::<Lang>().set_es(lang::es());
        }
        if let Some(t) = v.2.upgrade() {
            t.global::<Lang>().set_es(lang::es());
        }
        k.apply();
        s(Job::Refresh);
    };
    language();
    app.global::<Lang>().on_choose(move |l| {
        shell::write_setting("Language", l as u32);
        lang::load();
        language();
    });
    app.set_version(env!("CARGO_PKG_VERSION").into());

    tray.set_autostart(shell::autostart());
    let t = tray.as_weak();
    tray.on_toggle_autostart(move || {
        shell::set_autostart(!shell::autostart());
        if let Some(t) = t.upgrade() {
            t.set_autostart(shell::autostart());
        }
    });

    shell::themed_menus();
    // The icon follows the taskbar theme.
    let (t, shown) = (tray.as_weak(), Rc::new(Cell::new(None)));
    let theme = move || {
        let dark = shell::taskbar_dark();
        if shown.replace(Some(dark)) != Some(dark) {
            if let Some(t) = t.upgrade() {
                t.set_glyph(shell::tray_icon(dark));
            }
        }
    };
    theme();
    let watch = Timer::default();
    watch.start(TimerMode::Repeated, Duration::from_secs(2), theme);

    let a = app.as_weak();
    let s = send.clone();
    instance.on_second_start(move || {
        let s = s.clone();
        let _ = a.upgrade_in_event_loop(move |a| {
            show_window(&a);
            s(Job::Refresh);
        });
    });

    tray.show()?;
    send(Job::Refresh);
    if !tray_only {
        show_window(&app);
    }
    slint::run_event_loop_until_quit()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_level() {
        let s = |d| Some(Status { brightness: 50, contrast: 50, input: 15, dimming: Some(d) });
        assert_eq!(common_dimming(&[s(Dimming::High), s(Dimming::High)]), 3);
        assert_eq!(common_dimming(&[s(Dimming::High), None]), 3);
        assert_eq!(common_dimming(&[s(Dimming::High), s(Dimming::Off)]), -1);
        assert_eq!(common_dimming(&[]), -1);
    }

    #[test]
    fn queue_and_commands() {
        use Job::*;
        assert_eq!(
            compact(vec![(1, Brightness(1)), (1, Contrast(5)), (2, Brightness(9)), (1, Brightness(2)), (1, Refresh), (1, Brightness(3))]),
            [(1, Contrast(5)), (2, Brightness(9)), (1, Refresh), (1, Brightness(3))]
        );
        let p = |s: &str| parse(&s.split(' ').map(String::from).collect::<Vec<_>>());
        assert_eq!(p("brillo 40"), Some(Brightness(40)));
        assert_eq!((p("hdr on"), p("hdr off"), p("hdr")), (Some(Hdr(true)), Some(Hdr(false)), None));
        use crate::Dimming as D;
        assert_eq!((auto_level(true, Some(D::Low)), auto_level(false, Some(D::Low)), auto_level(false, None)), (D::High, D::Low, D::Off));
        assert_eq!((p("--bandeja"), p("--tray")), (None, None));
        for (en, es) in [("status", "estado"), ("brightness 40", "brillo 40"), ("contrast 7", "contraste 7"), ("local low", "local bajo"),
            ("local medium", "local medio"), ("local high", "local alto"), ("input dp1", "entrada dp1")] {
            assert!(p(en).is_some() && p(en) == p(es), "{en}");
        }
        let l = |s: &str| spanish(&s.split(' ').map(String::from).collect::<Vec<_>>());
        assert_eq!((l("status"), l("monitor 2 brillo 60"), l("local alto"), l("hdr on")), (Some(false), Some(true), Some(true), None));
        assert_eq!(p("local alto"), Some(Dimming(crate::Dimming::High)));
        assert_eq!(p("entrada hdmi2"), Some(Input(0x12)));
        assert_eq!((p("brillo 101"), p("brillo"), p("entrada vga")), (None, None, None));
    }
}
