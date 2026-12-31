//! Window, tray icon and quick panel.
use crate::fail::{Res, NOT_FOUND};
use crate::hotkeys::{self, Action};
use crate::hub::{self, Hub, Job, Task};
use crate::lang::{self, tr};
use crate::monitor::Status;
use crate::protocol::Level;
use crate::{display, flyout, os, shell, t};
use slint::{CloseRequestResponse, ComponentHandle, Global, Model, ModelRc, Timer, TimerMode, Weak};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;
use std::time::{Duration, Instant};

slint::include_modules!();

/// State of every monitor, for the flyout that shows them all. None: no answer.
fn read_all(hub: &mut Hub, selected: u32, status: &Res<Status>) -> Vec<Option<Status>> {
    let order = hub.order.clone();
    order.iter().map(|&k| if k == selected { status.as_ref().ok().copied() } else { hub.status(k).ok() }).collect()
}

fn level_index(l: Option<Level>) -> i32 {
    l.map_or(-1, |l| l as i32)
}

/// Level shared by every monitor that answered, or -1 if they differ.
fn common_level(all: &[Option<Status>]) -> i32 {
    let mut levels = all.iter().flatten().map(|s| level_index(s.level));
    let first = levels.next().unwrap_or(-1);
    if levels.all(|l| l == first) { first } else { -1 }
}

/// Of several queued changes of the same kind for one monitor, only the last matters.
fn compact(tasks: Vec<Task>) -> Vec<Task> {
    let kind = |t: &Task| (t.0, std::mem::discriminant(&t.1));
    (0..tasks.len()).filter(|&i| !tasks[i + 1..].iter().any(|t| kind(t) == kind(&tasks[i]))).map(|i| tasks[i]).collect()
}

/// Follows our monitors: HDR changes, whoever made them, and monitors that come back.
fn watch(send: impl Fn(Task)) {
    let mut last: HashMap<u32, bool> = HashMap::new();
    let mut before = Instant::now();
    loop {
        let screens = display::screens();
        last.retain(|k, _| screens.iter().any(|s| s.key == *k));
        // A long gap means the computer was asleep.
        let slept = std::mem::replace(&mut before, Instant::now()).elapsed() > Duration::from_secs(20);
        for s in screens {
            match last.insert(s.key, s.hdr) {
                Some(hdr) if hdr != s.hdr => send((s.key, Job::HdrSeen(s.hdr))),
                Some(_) if !slept => {}
                _ if hub::keeps() => send((s.key, Job::Restore)),
                _ => {}
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Copies the state of the "keep the level" option to the interface.
fn show_kept(m: &Monitor) {
    m.set_keep(hub::keeps());
    m.set_kept_sdr(hub::kept(false) as i32);
    m.set_kept_hdr(hub::kept(true) as i32);
}

/// Diagnostics of every monitor, ready to paste in a bug report.
fn diagnostics() -> Res<String> {
    let mut hub = Hub::default();
    hub.scan()?;
    let all: Res<Vec<String>> = hub.order.clone().into_iter().map(|k| hub.report(k, false)).collect();
    Ok(all?.join("\n\n"))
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
                Err(e) => error = e.text,
            }
        }
        if switched {
            std::thread::sleep(Duration::from_secs(3));
        }
        let selected = hub.resolve(SELECTED.load(SeqCst));
        let status = scan.and_then(|_| hub.status(selected));
        if let Err(e) = &status {
            hub.forget(selected);
            if error.is_empty() {
                error = e.text.clone();
            }
        }
        let screen = display::screen(selected);
        let model = hub.name(selected);
        let all = read_all(&mut hub, selected, &status);
        let levels: Vec<f32> = all.iter().map(|s| s.map_or(-1.0, |s| s.brightness as f32)).collect();
        let all_dimming = common_level(&all);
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
                show_kept(m);
                m.set_model(model.into());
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
                    m.set_dimming(level_index(s.level));
                }
            });
            if let Some(t) = v.2.upgrade() {
                let level = status.as_ref().ok().and_then(|s| s.level);
                t.set_tip(match &status {
                    Ok(s) => {
                        let level = level.map_or("?", |l| [("Off", "Off"), ("Low", "Bajo"), ("Medium", "Medio"), ("High", "Alto")].map(|(en, es)| tr(en, es))[l as usize]);
                        t!("{model}\nBrightness {}% · Local dimming {level}", "{model}\nBrillo {} % · Local dimming {level}", s.brightness).into()
                    }
                    Err(e) if e.code == NOT_FOUND => tr("Monitor not connected", "Monitor sin conexión").into(),
                    Err(_) => t!("{model}\nNo answer", "{model}\nSin respuesta").into(),
                });
                t.set_state(match (&status, level) {
                    (Err(_), _) => 0,
                    (_, None | Some(Level::Off)) => 1,
                    _ => 2,
                });
                t.invoke_redraw();
            }
        });
    }
}

fn show_window(a: &App) {
    let _ = a.show();
    finish_window(a.as_weak(), 100);
}

/// At startup the window takes a moment to exist: retry until it does.
fn finish_window(a: Weak<App>, tries: u32) {
    let Some(app) = a.upgrade() else { return };
    if shell::hwnd(app.window()).is_some() {
        app.set_mica(!os::windows_10() && flyout::mica(app.window()));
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

/// What a click on the tray icon does: open the panel, or switch local dimming between Off and High.
fn click_toggles() -> bool {
    os::read_setting("TrayClick") == Some(1)
}

/// Buttons of the About page. Each one works on its own thread, as both can take seconds.
fn support(app: &App) {
    let a = app.as_weak();
    app.global::<Support>().on_copy_diagnostics(move || {
        let Some(app) = a.upgrade() else { return };
        app.global::<Support>().set_copied(tr("Reading the monitor…", "Leyendo el monitor…").into());
        let a = a.clone();
        std::thread::spawn(move || {
            let text = match diagnostics() {
                Ok(d) if os::copy_text(&d) => tr("Copied. It does not include the serial number.", "Copiado. No incluye el número de serie.").to_string(),
                Ok(_) => tr("The clipboard is busy. Try again.", "El portapapeles está ocupado. Inténtalo de nuevo.").into(),
                Err(e) => e.text,
            };
            let _ = a.upgrade_in_event_loop(move |a| a.global::<Support>().set_copied(text.into()));
        });
    });
    let a = app.as_weak();
    app.global::<Support>().on_check_updates(move || {
        let Some(app) = a.upgrade() else { return };
        app.global::<Support>().set_update(tr("Checking…", "Buscando…").into());
        let a = a.clone();
        std::thread::spawn(move || {
            let (text, new) = match os::latest_version() {
                Ok(v) if os::newer(&v, env!("CARGO_PKG_VERSION")) => (t!("Version {v} is available.", "La versión {v} está disponible."), true),
                Ok(_) => (tr("You have the latest version.", "Tienes la última versión.").to_string(), false),
                Err(e) => (e.text, false),
            };
            let _ = a.upgrade_in_event_loop(move |a| {
                a.global::<Support>().set_update(text.into());
                a.global::<Support>().set_new_version(new);
            });
        });
    });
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

pub fn run(tray_only: bool) -> Result<(), slint::PlatformError> {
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
        watch(move |task| {
            let _ = t.send(task);
        })
    });
    let t = tx.clone();
    let wake = Mutex::new(t);
    os::on_screens_on(move || {
        if hub::keeps() {
            for k in KEYS.lock().unwrap().iter() {
                let _ = wake.lock().unwrap().send((*k, Job::Restore));
            }
        }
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
                t(k, Job::Level(Level::from_index(x)));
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
        }, |x| Job::Level(Level::from_index(x))));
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
        show_kept(&m);
        let (v, t) = (views.clone(), send_to.clone());
        let restore = move || {
            v.each(show_kept);
            for k in KEYS.lock().unwrap().iter() {
                t(*k, Job::Restore);
            }
        };
        let r = restore.clone();
        m.on_choose_keep(move |on| {
            hub::set_keeps(on);
            r();
        });
        m.on_choose_kept(move |hdr, level| {
            hub::keep(hdr, Level::from_index(level));
            restore();
        });
        let v = views.clone();
        m.set_click_toggles(click_toggles());
        m.on_choose_click(move |on| {
            os::write_setting("TrayClick", on as u32);
            v.each(|m| m.set_click_toggles(click_toggles()));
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

    let (a, f) = (app.as_weak(), flyout.clone());
    let on_tray = move |action| {
        if let Some(a) = a.upgrade() {
            run_action(action, &a.global::<Monitor>(), &f);
        }
    };
    let act = on_tray.clone();
    tray.on_pressed(move || act(if click_toggles() { Action::DimmingToggle } else { Action::Panel }));
    tray.on_open_panel(move || on_tray(Action::Panel));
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
    app.global::<Look>().set_windows_10(os::windows_10());
    panel.global::<Look>().set_windows_10(os::windows_10());
    support(&app);

    tray.set_autostart(shell::autostart());
    let t = tray.as_weak();
    tray.on_toggle_autostart(move || {
        shell::set_autostart(!shell::autostart());
        if let Some(t) = t.upgrade() {
            t.set_autostart(shell::autostart());
        }
    });

    shell::themed_menus();
    // The icon follows the taskbar theme and the state of local dimming.
    let (t, shown) = (tray.as_weak(), Cell::new(None));
    tray.on_redraw(move || {
        let Some(t) = t.upgrade() else { return };
        let look = (shell::taskbar_dark(), t.get_state());
        if shown.replace(Some(look)) != Some(look) {
            t.set_glyph(shell::tray_icon(look.0, look.1));
        }
    });
    tray.invoke_redraw();
    let theme = Timer::default();
    let t = tray.as_weak();
    theme.start(TimerMode::Repeated, Duration::from_secs(2), move || {
        if let Some(t) = t.upgrade() {
            t.invoke_redraw();
        }
    });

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
        let s = |d| Some(Status { brightness: 50, contrast: 50, input: 15, level: Some(d) });
        assert_eq!(common_level(&[s(Level::High), s(Level::High)]), 3);
        assert_eq!(common_level(&[s(Level::High), None]), 3);
        assert_eq!(common_level(&[s(Level::High), s(Level::Off)]), -1);
        assert_eq!(common_level(&[]), -1);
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
