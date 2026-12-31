//! Command line, in English and Spanish.
use crate::fail::{fail, Fail, Res, NOT_FOUND, USAGE};
use crate::hub::{quote, Hub, Job, SETTLE};
use crate::lang::{self, tr};
use crate::os;
use crate::protocol::Level;
use crate::t;

/// Name of each level (English, Spanish).
const LEVELS: [(&str, &str); 4] = [("off", "off"), ("low", "bajo"), ("medium", "medio"), ("high", "alto")];
const INPUTS: [(u8, &str); 4] = [(0x0F, "dp1"), (0x10, "dp2"), (0x11, "hdmi1"), (0x12, "hdmi2")];

const HELP: &str = "Usage: control-xiaomi [command]
  (no command)           opens the window and leaves the icon in the tray
  --tray                 tray icon only
  status [--json]        shows the current values
  brightness 0-100
  contrast 0-100
  local off|low|medium|high
  toggle                 local dimming: Off / High
  input dp1|dp2|hdmi1|hdmi2
  hdr on|off
  probe [--json]         diagnostics for a bug report; changes nothing
With several monitors, prefix \"monitor N\" (1 = leftmost):
  control-xiaomi monitor 2 brightness 60
Exit codes: 0 done, 1 error, 2 wrong command, 10 monitor not found, 11 no answer,
  12 change not accepted, 13 unknown firmware, 14 change left halfway,
  15 no permission (Linux)
Commands also work in Spanish: estado, brillo, contraste, entrada...";

const HELP_ES: &str = "Uso: control-xiaomi [orden]
  (sin orden)            abre la ventana y deja el icono en la bandeja
  --bandeja              solo el icono de la bandeja
  estado [--json]        muestra los valores actuales
  brillo 0-100
  contraste 0-100
  local off|bajo|medio|alto
  alternar               local dimming: Off / Alto
  entrada dp1|dp2|hdmi1|hdmi2
  hdr on|off
  diagnostico [--json]   datos para informar de un problema; no cambia nada
Con varios monitores, antepone \"monitor N\" (1 = el de más a la izquierda):
  control-xiaomi monitor 2 brillo 60
Códigos de salida: 0 hecho, 1 error, 2 orden incorrecta, 10 sin monitor, 11 sin respuesta,
  12 cambio no aceptado, 13 firmware desconocido, 14 cambio a medias,
  15 sin permiso (Linux)
Las órdenes también funcionan en inglés: status, brightness, contrast, input...";

fn help() -> String {
    let text = tr(HELP, HELP_ES);
    if cfg!(windows) {
        return text.into();
    }
    // No window, tray icon or HDR switch outside Windows.
    let lines: Vec<&str> = text.lines().filter(|l| !["(no command)", "(sin orden)", "--tray", "--bandeja", "hdr on"].iter().any(|w| l.contains(w))).collect();
    let hdr = tr("\n--hdr: add it if the monitor is showing HDR", "\n--hdr: añádelo si el monitor está mostrando HDR");
    lines.join("\n") + hdr
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Order {
    Do(Job),
    Probe,
}

fn parse(words: &[&str]) -> Option<Order> {
    let percent = |v: &str| v.parse().ok().filter(|v| *v <= 100);
    let job = match *words {
        ["probe" | "diagnostico" | "diagnóstico"] => return Some(Order::Probe),
        ["status" | "estado"] => Job::Refresh,
        ["brightness" | "brillo", v] => Job::Brightness(percent(v)?),
        ["contrast" | "contraste", v] => Job::Contrast(percent(v)?),
        ["local", v] => Job::Level(Level::ALL[LEVELS.iter().position(|l| l.0 == v || l.1 == v)?]),
        ["toggle" | "alternar"] => Job::Toggle,
        ["hdr", "on"] => Job::Hdr(true),
        ["hdr", "off"] => Job::Hdr(false),
        ["input" | "entrada", v] => Job::Input(INPUTS.iter().find(|i| i.1 == v)?.0),
        _ => return None,
    };
    Some(Order::Do(job))
}

/// The reply uses the language of the command. None: the words are the same in both.
fn spanish(words: &[&str]) -> Option<bool> {
    words.iter().find_map(|w| match *w {
        "status" | "brightness" | "contrast" | "input" | "low" | "medium" | "high" | "toggle" | "probe" | "--help" => Some(false),
        "estado" | "brillo" | "contraste" | "entrada" | "bajo" | "medio" | "alto" | "alternar" | "diagnostico" | "diagnóstico" | "--ayuda" => Some(true),
        _ => None,
    })
}

/// Runs a command and prints its result. Returns the exit code.
pub fn main(args: &[String]) -> i32 {
    match run(args) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            e.code as i32
        }
    }
}

fn run(args: &[String]) -> Res<String> {
    let mut words: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Some(es) = spanish(&words) {
        lang::set(es);
    }
    let help = help();
    let help = help.as_str();
    if matches!(words[..], ["--help" | "--ayuda"]) {
        return Ok(help.into());
    }
    let wrong = || Fail { code: USAGE, text: help.into() };
    let mut flag = |f: &str| {
        let n = words.len();
        words.retain(|w| *w != f);
        words.len() < n
    };
    let json = flag("--json");
    #[cfg(not(windows))]
    if flag("--hdr") {
        os::assume_hdr();
    }
    let (n, words) = match words[..] {
        ["monitor", n, ref rest @ ..] => (n.parse().ok().filter(|n| *n > 0).ok_or_else(wrong)?, rest.to_vec()),
        _ => (1usize, words),
    };
    let order = parse(&words).ok_or_else(wrong)?;
    if json && !matches!(order, Order::Probe | Order::Do(Job::Refresh)) {
        return Err(wrong());
    }

    let mut hub = Hub::default();
    hub.scan()?;
    let total = hub.order.len();
    let Some(&key) = hub.order.get(n - 1) else {
        return fail(NOT_FOUND, t!("Only {total} monitor(s) connected.", "Solo hay {total} monitor(es) conectado(s)."));
    };
    match order {
        Order::Probe => return hub.report(key, json),
        Order::Do(Job::Hdr(on)) => {
            // If the app is running, it takes care of the kept level.
            os::set_hdr(key, on)?;
            std::thread::sleep(SETTLE);
        }
        Order::Do(job) => hub.run(key, job)?,
    }
    if matches!(order, Order::Do(Job::Input(_))) {
        return Ok(tr("Input change sent.", "Cambio de entrada enviado.").into());
    }

    let s = hub.status(key)?;
    let level = s.level.map(|l| LEVELS[l as usize]);
    let input = INPUTS.iter().find(|i| i.0 == s.input).map(|i| i.1);
    let hdr = os::is_hdr(key);
    if json {
        let text = |v: Option<&str>| v.map_or("null".into(), quote);
        return Ok(format!(
            "{{\"monitor\": {n}, \"model\": {}, \"brightness\": {}, \"contrast\": {}, \"local_dimming\": {}, \"input\": {}, \"hdr\": {}}}",
            quote(hub.name(key)), s.brightness, s.contrast, text(level.map(|l| l.0)), text(input), hdr.map_or("null".into(), |h| h.to_string())
        ));
    }
    let level = level.map_or(tr("unknown", "no reconocido"), |l| tr(l.0, l.1));
    let input = input.unwrap_or(tr("unknown", "desconocida"));
    let mut out = if total > 1 { t!("monitor {n} of {total} | ", "monitor {n} de {total} | ") } else { String::new() };
    out += &t!(
        "brightness {} | contrast {} | local dimming {level} | input {input}",
        "brillo {} | contraste {} | local dimming {level} | entrada {input}",
        s.brightness,
        s.contrast
    );
    if let Some(h) = hdr {
        out += if h { " | HDR" } else { " | SDR" };
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_in_both_languages() {
        let p = |s: &str| parse(&s.split(' ').collect::<Vec<_>>());
        for (en, es, job) in [
            ("status", "estado", Job::Refresh), ("brightness 40", "brillo 40", Job::Brightness(40)), ("contrast 7", "contraste 7", Job::Contrast(7)),
            ("local low", "local bajo", Job::Level(Level::Low)), ("local medium", "local medio", Job::Level(Level::Medium)),
            ("local high", "local alto", Job::Level(Level::High)), ("local off", "local off", Job::Level(Level::Off)), ("toggle", "alternar", Job::Toggle),
            ("input hdmi2", "entrada hdmi2", Job::Input(0x12)), ("hdr on", "hdr on", Job::Hdr(true)), ("hdr off", "hdr off", Job::Hdr(false)),
        ] {
            assert_eq!((p(en), p(es)), (Some(Order::Do(job)), Some(Order::Do(job))), "{en}");
        }
        assert_eq!(p("probe"), Some(Order::Probe));
        for bad in ["brightness 101", "brightness", "input vga", "hdr", "--tray", "--bandeja", "local 3", ""] {
            assert_eq!(p(bad), None, "{bad}");
        }
        let l = |s: &str| spanish(&s.split(' ').collect::<Vec<_>>());
        assert_eq!((l("status"), l("monitor 2 brillo 60"), l("local alto"), l("hdr on")), (Some(false), Some(true), Some(true), None));
    }

    #[test]
    fn wrong_commands_have_their_own_code() {
        let r = |s: &str| run(&s.split(' ').map(String::from).collect::<Vec<_>>()).unwrap_err().code;
        assert_eq!((r("nonsense"), r("monitor 0 status"), r("toggle --json")), (USAGE, USAGE, USAGE));
        assert_eq!(quote("a\"b\\\n"), "\"a\\\"b\\\\\\u000a\"");
    }
}
