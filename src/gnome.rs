//! GNOME interface: libadwaita window and tray icon.
use crate::fail::{NOT_FOUND, NO_ACCESS};
use crate::hub::{self, compact, Hub, Job, Task};
use crate::lang::{self, tr};
use crate::monitor::Status;
use crate::os;
use crate::protocol::Level;
use crate::t;
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

const ID: &str = "io.github.koge97.ControlXiaomi";
const REPO: &str = "https://github.com/koge97/Xiaomi-G-Pro-27i-Controller";
const INPUTS: [(u8, &str); 4] = [(0x0F, "DisplayPort 1"), (0x10, "DisplayPort 2"), (0x11, "HDMI 1"), (0x12, "HDMI 2")];

/// Goes up with every change made in the interface. A read started earlier must not overwrite it.
static EDITS: AtomicU32 = AtomicU32::new(0);
/// Monitor chosen in the interface.
static SELECTED: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static UI: RefCell<Option<Rc<Ui>>> = const { RefCell::new(None) };
}

/// Runs `f` on the interface thread.
fn on_ui(f: impl FnOnce(&Rc<Ui>) + Send + 'static) {
    glib::idle_add_once(move || {
        let ui = UI.with(|u| u.borrow().clone());
        if let Some(ui) = ui {
            f(&ui);
        }
    });
}

fn level_name(l: Level) -> &'static str {
    match l {
        Level::Off => "Off",
        Level::Low => tr("Low", "Bajo"),
        Level::Medium => tr("Medium", "Medio"),
        Level::High => tr("High", "Alto"),
    }
}

/// What the worker found out, for the interface.
struct Seen {
    order: Vec<u32>,
    selected: u32,
    model: &'static str,
    status: Option<Status>,
    /// Text, and code from `fail`.
    error: Option<(String, u8)>,
    edits: u32,
}

fn worker(rx: Receiver<Task>) {
    let mut hub = Hub::default();
    while let Ok(first) = rx.recv() {
        on_ui(|ui| ui.spinner.set_visible(true));
        let jobs = compact(std::iter::once(first).chain(rx.try_iter()).collect());
        let edits = EDITS.load(SeqCst);
        let (mut error, mut switched) = (None, false);
        let scan = hub.scan();
        for (key, job) in jobs {
            for key in hub.targets((key, job)) {
                match hub.run(key, job) {
                    Ok(()) => switched |= matches!(job, Job::Input(_)),
                    Err(e) => error = Some((e.text, e.code)),
                }
            }
        }
        if switched {
            std::thread::sleep(Duration::from_secs(3));
        }
        let selected = hub.resolve(SELECTED.load(SeqCst));
        let status = match scan.and_then(|_| hub.status(selected)) {
            Ok(s) => Some(s),
            Err(e) => {
                hub.forget(selected);
                // Not being connected explains any other failure.
                error = Some((e.text, e.code));
                None
            }
        };
        let seen = Seen { order: hub.order.clone(), selected, model: hub.name(selected), status, error, edits };
        on_ui(move |ui| ui.show(seen));
    }
}

struct Ui {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    title: adw::WindowTitle,
    spinner: adw::Spinner,
    pages: gtk::Stack,
    away: adw::StatusPage,
    monitors: adw::PreferencesGroup,
    monitor: adw::ComboRow,
    brightness: gtk::Scale,
    contrast: gtk::Scale,
    level: adw::ToggleGroup,
    keep: adw::ExpanderRow,
    kept: [adw::ComboRow; 2], // SDR, HDR
    input: adw::ComboRow,
    hdr: adw::ActionRow,
    tray: RefCell<Option<ksni::blocking::Handle<Tray>>>,
    keys: RefCell<Vec<u32>>,
    current_input: Cell<u8>,
    /// What the Quick Settings extension sees.
    shared: RefCell<Shared>,
    /// The extension is running: it replaces the tray icon.
    extension: Cell<bool>,
    /// The program itself is moving the controls.
    quiet: Cell<bool>,
    tx: Sender<Task>,
}

fn slider(name: &str) -> gtk::Scale {
    let s = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    s.set_width_request(250);
    s.set_draw_value(true);
    s.set_value_pos(gtk::PositionType::Right);
    s.set_valign(gtk::Align::Center);
    s.update_property(&[gtk::accessible::Property::Label(name)]);
    s
}

fn slider_row(icon: &str, name: &str, s: &gtk::Scale) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(name).build();
    row.add_prefix(&gtk::Image::from_icon_name(icon));
    row.add_suffix(s);
    row
}

fn choices(title: &str, names: &[&str]) -> adw::ComboRow {
    adw::ComboRow::builder().title(title).model(&gtk::StringList::new(names)).build()
}

impl Ui {
    fn new(app: &adw::Application, tx: Sender<Task>) -> Rc<Self> {
        let title = adw::WindowTitle::new("Xiaomi G Pro 27i", "");
        let spinner = adw::Spinner::new();
        let refresh = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text(tr("Refresh", "Actualizar")).action_name("app.refresh").build();
        let menu = gio::Menu::new();
        menu.append(Some(tr("Start at login", "Iniciar con la sesión")), Some("app.autostart"));
        menu.append(Some(tr("Add to Quick Settings", "Añadir a los ajustes rápidos")), Some("app.extension"));
        let last = gio::Menu::new();
        last.append(Some(tr("About", "Acerca de")), Some("app.about"));
        last.append(Some(tr("Quit", "Salir")), Some("app.quit"));
        menu.append_section(None, &last);
        let more = gtk::MenuButton::builder().icon_name("open-menu-symbolic").primary(true).tooltip_text(tr("Main menu", "Menú principal")).menu_model(&menu).build();
        let bar = adw::HeaderBar::builder().title_widget(&title).build();
        bar.pack_start(&refresh);
        bar.pack_start(&spinner);
        bar.pack_end(&more);

        let page = adw::PreferencesPage::new();
        let group = |title: &str, about: &str| {
            let g = adw::PreferencesGroup::builder().title(title).description(about).build();
            page.add(&g);
            g
        };
        let monitors = group("", "");
        let monitor = choices("Monitor", &[]);
        monitor.set_subtitle(tr("Every control applies to this one", "Todos los controles se aplican a este"));
        monitors.add(&monitor);

        let image = group(tr("Image", "Imagen"), "");
        let names = [tr("Brightness", "Brillo"), tr("Contrast", "Contraste")];
        let brightness = slider(names[0]);
        let contrast = slider(names[1]);
        image.add(&slider_row("display-brightness-symbolic", names[0], &brightness));
        image.add(&slider_row("io.github.koge97.ControlXiaomi-contrast-symbolic", names[1], &contrast));

        let dimming = group("Local dimming", tr("Deeper blacks, dimming each zone of the backlight", "Negros más profundos: atenúa cada zona de la retroiluminación"));
        let level = adw::ToggleGroup::builder().homogeneous(true).build();
        for l in Level::ALL {
            level.add(adw::Toggle::builder().label(level_name(l)).build());
        }
        dimming.add(&level);

        let names = Level::ALL.map(level_name);
        let kept = [choices(tr("In SDR", "En SDR"), &names), choices(tr("In HDR", "En HDR"), &names)];
        let keep = adw::ExpanderRow::builder().title(tr("Keep my level", "Mantener mi nivel"))
            .subtitle(tr("The monitor forgets it when it turns off or HDR changes", "El monitor lo olvida al apagarse o al cambiar el HDR")).show_enable_switch(true).build();
        kept.iter().for_each(|k| keep.add_row(k));
        group("", "").add(&keep);

        let signal = group(tr("Signal", "Señal"), "");
        let input = choices(tr("Input", "Entrada"), &INPUTS.map(|i| i.1));
        signal.add(&input);
        let hdr = adw::ActionRow::builder().title("HDR").build();
        let settings = gtk::Button::builder().label(tr("Display Settings", "Ajustes de pantalla")).valign(gtk::Align::Center).build();
        settings.connect_clicked(|_| {
            let _ = gio::AppInfo::create_from_commandline("gnome-control-center display", None, gio::AppInfoCreateFlags::NONE)
                .and_then(|a| a.launch(&[], gio::AppLaunchContext::NONE));
        });
        hdr.add_suffix(&settings);
        signal.add(&hdr);

        let away = adw::StatusPage::builder().icon_name("video-display-symbolic").build();
        let retry = gtk::Button::builder().label(tr("Try Again", "Reintentar")).action_name("app.refresh").halign(gtk::Align::Center).css_classes(["pill", "suggested-action"]).build();
        away.set_child(Some(&retry));
        let first = adw::StatusPage::builder().title(tr("Looking for the monitor…", "Buscando el monitor…")).build();
        first.set_paintable(Some(&adw::SpinnerPaintable::new(Some(&first))));
        let pages = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).build();
        pages.add_named(&first, Some("first"));
        pages.add_named(&page, Some("controls"));
        pages.add_named(&away, Some("away"));

        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&pages));
        let view = adw::ToolbarView::new();
        view.add_top_bar(&bar);
        view.set_content(Some(&toasts));
        let window = adw::ApplicationWindow::builder().application(app).title("Xiaomi G Pro 27i").icon_name(ID)
            .default_width(520).default_height(760).width_request(360).height_request(300).content(&view).build();

        let ui = Rc::new(Ui {
            window, toasts, title, spinner, pages, away, monitors, monitor, brightness, contrast, level, keep, kept, input, hdr, tx,
            tray: RefCell::new(None),
            keys: RefCell::default(),
            current_input: Cell::new(0),
            shared: RefCell::default(),
            extension: Cell::new(false),
            quiet: Cell::new(false),
        });
        ui.connect();
        ui.show_kept();
        ui
    }

    /// Notes a change made by the user and sends it to the chosen monitor.
    fn change(&self, job: Job) {
        EDITS.fetch_add(1, SeqCst);
        let _ = self.tx.send((SELECTED.load(SeqCst), job));
    }

    fn refresh(&self) {
        let _ = self.tx.send((SELECTED.load(SeqCst), Job::Refresh));
    }

    fn everyone(&self, job: Job) {
        for k in self.keys.borrow().iter() {
            let _ = self.tx.send((*k, job));
        }
    }

    fn connect(self: &Rc<Self>) {
        let me = Rc::downgrade(self);
        // Calls `f` only if it was the user who moved the control.
        let user = move |f: fn(&Rc<Ui>)| {
            let me = me.clone();
            move || {
                if let Some(ui) = me.upgrade().filter(|ui| !ui.quiet.get()) {
                    f(&ui);
                }
            }
        };
        for (scale, job) in [(&self.brightness, Job::Brightness as fn(u8) -> Job), (&self.contrast, Job::Contrast)] {
            // Sent when the slider rests, not at every step.
            let (me, turn) = (Rc::downgrade(self), Rc::new(Cell::new(0u32)));
            scale.connect_value_changed(move |s| {
                if me.upgrade().is_none_or(|ui| ui.quiet.get()) {
                    return;
                }
                EDITS.fetch_add(1, SeqCst);
                turn.set(turn.get().wrapping_add(1));
                let (me, turn, mine, v) = (me.clone(), turn.clone(), turn.get(), s.value().round() as u8);
                glib::timeout_add_local_once(Duration::from_millis(150), move || {
                    if let Some(ui) = me.upgrade().filter(|_| turn.get() == mine) {
                        ui.change(job(v));
                    }
                });
            });
        }
        let f = user(|ui| {
            if ui.level.active() < 4 {
                ui.change(Job::Level(Level::from_index(ui.level.active() as i32)));
            }
        });
        self.level.connect_active_notify(move |_| f());
        let f = user(|ui| {
            let on = ui.keep.enables_expansion();
            if let (true, Some(l)) = (on, (ui.level.active() < 4).then(|| Level::from_index(ui.level.active() as i32))) {
                hub::start_keeping(os::is_hdr(0).unwrap_or(false), l);
            }
            hub::set_keeps(on);
            ui.everyone(Job::Restore);
        });
        self.keep.connect_enable_expansion_notify(move |_| f());
        for row in &self.kept {
            let f = user(|ui| {
                for (hdr, k) in [false, true].into_iter().zip(&ui.kept) {
                    hub::keep(hdr, Level::from_index(k.selected() as i32));
                }
                ui.everyone(Job::Restore);
            });
            row.connect_selected_notify(move |_| f());
        }
        let f = user(|ui| {
            let Some(key) = ui.keys.borrow().get(ui.monitor.selected() as usize).copied() else { return };
            SELECTED.store(key, SeqCst);
            ui.change(Job::Refresh);
        });
        self.monitor.connect_selected_notify(move |_| f());
        let f = user(|ui| ui.ask_input());
        self.input.connect_selected_notify(move |_| f());

        let me = Rc::downgrade(self);
        self.window.connect_close_request(move |w| {
            let Some(ui) = me.upgrade() else { return glib::Propagation::Proceed };
            // Stay in the background only if there is a way back or a level to keep.
            if ui.tray.borrow().is_some() || ui.extension.get() || hub::keeps() {
                w.set_visible(false);
                return glib::Propagation::Stop;
            }
            if let Some(app) = w.application() {
                app.quit();
            }
            glib::Propagation::Proceed
        });
    }

    fn quietly(&self, f: impl FnOnce()) {
        self.quiet.set(true);
        f();
        self.quiet.set(false);
    }

    fn select_input(&self) {
        let at = INPUTS.iter().position(|i| i.0 == self.current_input.get()).map_or(gtk::INVALID_LIST_POSITION, |i| i as u32);
        self.quietly(|| self.input.set_selected(at));
    }

    /// Switching input stops showing this computer: ask first.
    fn ask_input(self: &Rc<Self>) {
        let Some(&(code, name)) = INPUTS.get(self.input.selected() as usize) else { return };
        if code == self.current_input.get() {
            return;
        }
        let now = INPUTS.iter().find(|i| i.0 == self.current_input.get()).map_or("?", |i| i.1);
        let d = adw::AlertDialog::new(Some(&t!("Switch to {name}?", "¿Cambiar a {name}?")), Some(&t!(
            "The monitor will stop showing this computer. If nothing is connected there, go back with the joystick: Input → {now}.",
            "El monitor dejará de mostrar este equipo. Si no hay nada conectado ahí, vuelve con el joystick: Entrada → {now}."
        )));
        d.add_responses(&[("cancel", tr("Cancel", "Cancelar")), ("switch", tr("Switch", "Cambiar"))]);
        d.set_response_appearance("switch", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("cancel"));
        d.set_close_response("cancel");
        let me = Rc::downgrade(self);
        d.connect_response(None, move |_, answer| {
            let Some(ui) = me.upgrade() else { return };
            if answer == "switch" {
                ui.change(Job::Input(code));
            } else {
                ui.select_input();
            }
        });
        d.present(Some(&self.window));
    }

    fn show_kept(&self) {
        self.quietly(|| {
            self.keep.set_enable_expansion(hub::keeps());
            for (hdr, k) in [false, true].into_iter().zip(&self.kept) {
                k.set_selected(hub::kept(hdr) as u32);
            }
        });
    }

    fn show(&self, seen: Seen) {
        self.spinner.set_visible(false);
        let level = seen.status.and_then(|s| s.level);
        if let Some(t) = self.tray.borrow().as_ref() {
            let (connected, level) = (seen.status.is_some(), level);
            t.update(move |t| (t.connected, t.level) = (connected, level));
        }
        if seen.status.is_none() || EDITS.load(SeqCst) == seen.edits {
            self.share(seen.status, seen.model);
        }
        let Some(s) = seen.status else {
            let (text, code) = seen.error.unwrap_or_default();
            self.away.set_title(match code {
                NOT_FOUND => tr("Monitor Not Found", "Monitor no encontrado"),
                NO_ACCESS => tr("Permission Needed", "Falta permiso"),
                _ => tr("The Monitor Does Not Answer", "El monitor no responde"),
            });
            self.away.set_description(Some(&text));
            self.title.set_subtitle("");
            self.pages.set_visible_child_name("away");
            return;
        };
        if let Some((text, _)) = seen.error {
            self.toasts.add_toast(adw::Toast::builder().title(glib::markup_escape_text(&text)).timeout(6).build());
        }
        self.pages.set_visible_child_name("controls");
        if EDITS.load(SeqCst) != seen.edits {
            return; // something newer is on its way
        }
        SELECTED.store(seen.selected, SeqCst);
        self.current_input.set(s.input);
        self.quietly(|| {
            if *self.keys.borrow() != seen.order {
                let names: Vec<String> = (1..=seen.order.len()).map(|i| format!("Monitor {i}")).collect();
                self.monitor.set_model(Some(&gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>())));
                self.monitors.set_visible(seen.order.len() > 1);
                self.keys.replace(seen.order.clone());
            }
            self.monitor.set_selected(seen.order.iter().position(|k| *k == seen.selected).unwrap_or(0) as u32);
            self.brightness.set_value(s.brightness as f64);
            self.contrast.set_value(s.contrast as f64);
            self.level.set_active(level.map_or(gtk::INVALID_LIST_POSITION, |l| l as u32));
        });
        self.select_input();
        self.show_kept();
        let hdr = os::is_hdr(seen.selected);
        self.hdr.set_subtitle(match hdr {
            Some(true) => tr("On", "Activado"),
            Some(false) => tr("Off", "Desactivado"),
            None => tr("Unknown on this desktop", "No se puede saber en este escritorio"),
        });
        self.title.set_title(seen.model);
        let input = INPUTS.iter().find(|i| i.0 == s.input).map_or("", |i| i.1);
        self.title.set_subtitle(&match hdr {
            Some(h) => format!("{input} · {}", if h { "HDR" } else { "SDR" }),
            None => input.into(),
        });
    }
}

// ---------------------------------------------------------------- Tray icon

struct Tray {
    connected: bool,
    level: Option<Level>,
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        ID.into()
    }
    fn title(&self) -> String {
        "Xiaomi G Pro 27i".into()
    }
    fn icon_name(&self) -> String {
        let lit = self.connected && !matches!(self.level, None | Some(Level::Off));
        format!("{ID}{}-symbolic", if lit { "" } else { "-off" })
    }
    fn activate(&mut self, _: i32, _: i32) {
        on_ui(|ui| ui.window.present());
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{RadioGroup, RadioItem, StandardItem};
        let item = |label: &str, f: fn(&Rc<Ui>)| StandardItem { label: label.into(), activate: Box::new(move |_: &mut Self| on_ui(f)), ..Default::default() }.into();
        vec![
            item(tr("Open", "Abrir"), |ui| ui.window.present()),
            ksni::MenuItem::Separator,
            StandardItem { label: "Local dimming".into(), enabled: false, ..Default::default() }.into(),
            RadioGroup {
                selected: self.level.map_or(usize::MAX, |l| l as usize),
                select: Box::new(|t: &mut Self, i| {
                    let l = Level::from_index(i as i32);
                    t.level = Some(l);
                    on_ui(move |ui| ui.change(Job::Level(l)));
                }),
                options: Level::ALL.map(|l| RadioItem { label: level_name(l).into(), enabled: self.connected, ..Default::default() }).into(),
            }.into(),
            ksni::MenuItem::Separator,
            item(tr("Quit", "Salir"), |ui| {
                if let Some(a) = ui.window.application() {
                    a.quit();
                }
            }),
        ]
    }
}

// ---------------------------------------------------------------- Quick Settings extension

const EXTENSION: &str = "control-xiaomi@koge97.github.io";
const CONTROL: &str = "io.github.koge97.ControlXiaomi.Control";
const CONTROL_PATH: &str = "/io/github/koge97/ControlXiaomi/Control";
const CONTROL_XML: &str = r#"<node><interface name="io.github.koge97.ControlXiaomi.Control">
  <method name="SetBrightness"><arg type="u" direction="in"/></method>
  <method name="SetContrast"><arg type="u" direction="in"/></method>
  <method name="SetLevel"><arg type="u" direction="in"/></method>
  <method name="Refresh"/>
  <method name="Open"/>
  <property name="Connected" type="b" access="read"/>
  <property name="Model" type="s" access="read"/>
  <property name="Brightness" type="u" access="read"/>
  <property name="Contrast" type="u" access="read"/>
  <property name="Level" type="i" access="read"/>
</interface></node>"#;

#[derive(Clone, Copy, Default, PartialEq)]
struct Shared {
    status: Option<Status>,
    model: &'static str,
}

impl Shared {
    fn property(&self, name: &str) -> glib::Variant {
        let s = self.status.as_ref();
        match name {
            "Connected" => s.is_some().to_variant(),
            "Model" => self.model.to_variant(),
            "Brightness" => s.map_or(0, |s| s.brightness as u32).to_variant(),
            "Contrast" => s.map_or(0, |s| s.contrast as u32).to_variant(),
            _ => s.and_then(|s| s.level).map_or(-1, |l| l as i32).to_variant(),
        }
    }
}

impl Ui {
    /// Tells the extension what changed.
    fn share(&self, status: Option<Status>, model: &'static str) {
        let now = Shared { status, model };
        if self.shared.replace(now) == now {
            return;
        }
        let Some(bus) = self.window.application().and_then(|a| a.dbus_connection()) else { return };
        let all = glib::VariantDict::new(None);
        for name in ["Connected", "Model", "Brightness", "Contrast", "Level"] {
            all.insert_value(name, &now.property(name));
        }
        let body = glib::Variant::tuple_from_iter([CONTROL.to_variant(), all.end(), Vec::<String>::new().to_variant()]);
        let _ = bus.emit_signal(None, CONTROL_PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged", Some(&body));
    }

    fn command(self: &Rc<Self>, name: &str, value: Option<u32>) {
        let v = value.unwrap_or(0);
        match name {
            "SetBrightness" => self.change(Job::Brightness(v.min(100) as u8)),
            "SetContrast" => self.change(Job::Contrast(v.min(100) as u8)),
            "SetLevel" => self.change(Job::Level(Level::from_index(v.min(3) as i32))),
            "Open" => self.window.present(),
            _ => self.refresh(),
        }
    }
}

/// Offers the monitor to the extension, and steps aside with the tray icon while it runs.
fn serve(ui: &Rc<Ui>, app: &adw::Application) {
    let node = gio::DBusNodeInfo::for_xml(CONTROL_XML).expect("interface");
    let Some((bus, about)) = app.dbus_connection().zip(node.lookup_interface(CONTROL)) else { return add_tray() };
    let (commands, properties) = (Rc::downgrade(ui), Rc::downgrade(ui));
    let done = bus.register_object(CONTROL_PATH, &about)
        .method_call(move |_, _, _, _, name, args, answer| {
            if let Some(ui) = commands.upgrade() {
                ui.command(name, args.try_child_value(0).and_then(|v| v.get()));
            }
            answer.return_value(None);
        })
        .property(move |_, _, _, _, name| properties.upgrade().map_or_else(|| Shared::default().property(name), |ui| ui.shared.borrow().property(name)))
        .build();
    if done.is_ok() {
        gio::bus_own_name_on_connection(&bus, CONTROL, gio::BusNameOwnerFlags::NONE, |_, _| {}, |_, _| {});
    }
    let (here, gone) = (Rc::downgrade(ui), Rc::downgrade(ui));
    gio::bus_watch_name_on_connection(&bus, &format!("{ID}.Shell"), gio::BusNameWatcherFlags::NONE, move |_, _, _| {
        if let Some(ui) = here.upgrade() {
            ui.extension.set(true);
            if let Some(t) = ui.tray.take() {
                std::thread::spawn(move || t.shutdown().wait());
            }
        }
    }, move |_, _| {
        if let Some(ui) = gone.upgrade() {
            ui.extension.set(false);
            add_tray();
        }
    });
}

/// Without a tray (GNOME needs an extension; Ubuntu includes it) the program works the same.
fn add_tray() {
    std::thread::spawn(|| {
        use ksni::blocking::TrayMethods;
        if let Ok(t) = (Tray { connected: false, level: None }).spawn() {
            on_ui(move |ui| {
                if ui.extension.get() || ui.tray.borrow().is_some() {
                    std::thread::spawn(move || t.shutdown().wait());
                    return;
                }
                ui.tray.replace(Some(t));
                ui.refresh();
            });
        }
    });
}

/// Turns the extension on. GNOME only knows about extensions installed before signing in.
fn enable_extension(ui: &Rc<Ui>) {
    let name = "org.gnome.Shell.Extensions";
    let on = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).and_then(|bus| {
        bus.call_sync(Some(name), "/org/gnome/Shell", name, "EnableExtension", Some(&(EXTENSION,).to_variant()), None, gio::DBusCallFlags::NONE, 3000, gio::Cancellable::NONE)
    });
    let on = on.ok().and_then(|v| v.try_child_value(0)?.get::<bool>()) == Some(true);
    ui.toasts.add_toast(adw::Toast::new(if on {
        tr("Added to Quick Settings", "Añadido a los ajustes rápidos")
    } else {
        tr("Sign out and back in, then try again", "Cierra la sesión, vuelve a entrar e inténtalo de nuevo")
    }));
}

// ---------------------------------------------------------------- Desktop

/// HDR state of our monitor, according to GNOME (48 or later).
fn desktop_hdr() -> Option<bool> {
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let name = "org.gnome.Mutter.DisplayConfig";
    let r = bus.call_sync(Some(name), "/org/gnome/Mutter/DisplayConfig", name, "GetCurrentState", None, None, gio::DBusCallFlags::NONE, 1500, gio::Cancellable::NONE).ok()?;
    color_mode(&r)
}

/// `GetCurrentState`: serial, monitors ((connector, vendor, product, serial), modes, properties), ...
fn color_mode(state: &glib::Variant) -> Option<bool> {
    let ours = state.try_child_value(1)?.iter().find(|m| m.child_value(0).child_value(1).str() == Some("XMI"))?;
    let mode = glib::VariantDict::new(Some(&ours.child_value(2))).lookup::<u32>("color-mode").ok()??;
    Some(mode == 1)
}

/// The displays changed, or came back: HDR may be different and the level may be lost.
fn displays_changed() {
    let before = os::is_hdr(0);
    let now = desktop_hdr();
    os::know_hdr(now);
    on_ui(move |ui| match now {
        Some(h) if before.is_some_and(|b| b != h) => ui.everyone(Job::HdrSeen(h)),
        _ if hub::keeps() => ui.everyone(Job::Restore),
        _ => ui.refresh(),
    });
}

/// Calls `displays_changed` when the displays change, after sleep and when the lock screen goes away.
fn watch() {
    let listen = |bus: gio::BusType, name: &'static str, path: &'static str, signal: &'static str, matters: fn(Option<bool>) -> bool| {
        glib::spawn_future_local(async move {
            let Ok(proxy) = gio::DBusProxy::for_bus_future(bus, gio::DBusProxyFlags::DO_NOT_AUTO_START, None, name, path, name).await else { return };
            proxy.connect_local("g-signal", false, move |v| {
                let args = v[3].get::<glib::Variant>().ok().and_then(|a| a.try_child_value(0)?.get::<bool>());
                if v[2].get::<&str>() == Ok(signal) && matters(args) {
                    displays_changed();
                }
                None
            });
            std::mem::forget(proxy); // listens for as long as the program runs
        });
    };
    let ended = |on: Option<bool>| on == Some(false);
    listen(gio::BusType::Session, "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig", "MonitorsChanged", |_| true);
    listen(gio::BusType::System, "org.freedesktop.login1.Manager", "/org/freedesktop/login1", "PrepareForSleep", ended);
    listen(gio::BusType::Session, "org.gnome.ScreenSaver", "/org/gnome/ScreenSaver", "ActiveChanged", ended);
}

fn autostart_file() -> Option<std::path::PathBuf> {
    Some(os::config_dir()?.join(format!("autostart/{ID}.desktop")))
}

fn set_autostart(on: bool) -> std::io::Result<()> {
    let Some(path) = autostart_file() else { return Ok(()) };
    if !on {
        return std::fs::remove_file(path);
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let exe = std::env::current_exe()?.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
    std::fs::write(path, format!("[Desktop Entry]\nType=Application\nName=Xiaomi G Pro 27i Controller\nExec=\"{exe}\" --tray\nIcon={ID}\n"))
}

fn about(ui: &Ui) {
    let d = adw::AboutDialog::builder()
        .application_name(tr("Xiaomi G Pro 27i Controller", "Control Xiaomi G Pro 27i"))
        .application_icon(ID)
        .developer_name("Koge")
        .version(env!("CARGO_PKG_VERSION"))
        .website(REPO)
        .issue_url(format!("{REPO}/issues"))
        .license_type(gtk::License::Gpl30)
        .comments(tr("Unofficial program, not affiliated with Xiaomi.", "Programa no oficial, sin relación con Xiaomi."))
        .debug_info(tr("Reading the monitor…", "Leyendo el monitor…"))
        .debug_info_filename("control-xiaomi.txt")
        .build();
    d.present(Some(&ui.window));
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut hub = Hub::default();
        let text = hub.scan().and_then(|_| hub.order.clone().into_iter().map(|k| hub.report(k, false)).collect::<Result<Vec<_>, _>>());
        let _ = tx.send(text.map_or_else(|e| e.text, |all| all.join("\n\n")));
    });
    glib::timeout_add_local(Duration::from_millis(200), move || match rx.try_recv() {
        Ok(text) => {
            d.set_debug_info(&text);
            glib::ControlFlow::Break
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(_) => glib::ControlFlow::Break,
    });
}

fn start(app: &adw::Application) -> Rc<Ui> {
    let (tx, rx) = channel();
    os::know_hdr(desktop_hdr());
    std::thread::spawn(move || worker(rx));
    let ui = Ui::new(app, tx);
    UI.with(|u| u.replace(Some(ui.clone())));

    let action = |name: &str, keys: &[&str], f: fn(&Rc<Ui>)| {
        let a = gio::SimpleAction::new(name, None);
        a.connect_activate(move |_, _| on_ui(f));
        app.add_action(&a);
        app.set_accels_for_action(&format!("app.{name}"), keys);
    };
    action("refresh", &["<Ctrl>r", "F5"], |ui| ui.refresh());
    action("extension", &[], enable_extension);
    action("about", &[], |ui| about(ui));
    action("quit", &["<Ctrl>q"], |ui| {
        if let Some(a) = ui.window.application() {
            a.quit();
        }
    });
    let auto = gio::SimpleAction::new_stateful("autostart", None, &autostart_file().is_some_and(|p| p.exists()).to_variant());
    auto.connect_activate(|a, _| {
        let on = a.state().and_then(|s| s.get::<bool>()) != Some(true);
        if set_autostart(on).is_ok() {
            a.set_state(&on.to_variant());
        }
    });
    app.add_action(&auto);

    serve(&ui, app);
    watch();
    let _ = ui.tx.send((0, if hub::keeps() { Job::Restore } else { Job::Refresh }));
    ui
}

/// Returns the exit code. `hidden`: start with the tray icon only.
pub fn run(hidden: bool) -> i32 {
    lang::load();
    let app = adw::Application::builder().application_id(ID).build();
    let hidden = Cell::new(hidden);
    let hold = RefCell::new(None);
    app.connect_activate(move |app| {
        let ui = UI.with(|u| u.borrow().clone()).unwrap_or_else(|| {
            hold.replace(Some(app.hold()));
            start(app)
        });
        if !hidden.replace(false) {
            ui.window.present();
        }
        #[cfg(feature = "demo")]
        shots(&ui);
    });
    i32::from(app.run_with_args::<&str>(&[]).get())
}

/// Saves pictures of the window to the folder in CONTROL_XIAOMI_SHOTS and quits.
#[cfg(feature = "demo")]
fn shots(ui: &Rc<Ui>) {
    let Some(dir) = std::env::var_os("CONTROL_XIAOMI_SHOTS").map(std::path::PathBuf::from) else { return };
    let ui = ui.clone();
    if let Some(s) = gtk::Settings::default() {
        s.set_gtk_enable_animations(false);
    }
    if std::env::var_os("CONTROL_XIAOMI_DARK").is_some() {
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
    }
    glib::spawn_future_local(async move {
        let shot = |name: &str| {
            let (w, h) = (ui.window.width(), ui.window.height());
            let snapshot = gtk::Snapshot::new();
            gtk::WidgetPaintable::new(Some(&ui.window)).snapshot(&snapshot, w as f64, h as f64);
            let r = gtk::gsk::CairoRenderer::new();
            if let (Some(node), Ok(())) = (snapshot.to_node(), r.realize(None)) {
                let _ = r.render_texture(node, None).save_to_png(dir.join(name));
                r.unrealize();
            }
        };
        let wait = |ms| glib::timeout_future(Duration::from_millis(ms));
        wait(3000).await;
        shot("window.png");
        ui.level.set_active(3);
        ui.brightness.set_value(40.0);
        ui.keep.set_enable_expansion(true);
        ui.keep.set_expanded(true);
        wait(3500).await;
        shot("changed.png");
        ui.input.set_selected(2);
        wait(2500).await;
        println!("dialog {}", ui.window.visible_dialog().is_some());
        shot("input.png");
        ui.window.visible_dialog().inspect(|d| d.force_close());
        wait(600).await;
        about(&ui);
        wait(2500).await;
        shot("about.png");
        println!("level {:?} brightness {} keeps {}", ui.level.active(), ui.brightness.value(), hub::keeps());
        if let Some(a) = ui.window.application() {
            a.quit();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdr_from_gnome() {
        let state = |vendor: &str, mode: &str| {
            let text = format!("(uint32 1, [(('DP-1', '{vendor}', 'Mi Monitor', '0'), [('m', 2560, 1440, 180.0, 1.0, [1.0], @a{{sv}} {{}})], {mode})], @a(iiduba(ssss)a{{sv}}) [], @a{{sv}} {{}})");
            color_mode(&glib::Variant::parse(None, &text).unwrap())
        };
        assert_eq!(state("XMI", "{'color-mode': <uint32 1>}"), Some(true));
        assert_eq!(state("XMI", "{'color-mode': <uint32 0>}"), Some(false));
        assert_eq!(state("XMI", "@a{sv} {}"), None);
        assert_eq!(state("HPN", "{'color-mode': <uint32 1>}"), None);
    }
}
