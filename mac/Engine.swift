// What the views show and ask for. The Rust engine does the work, always off the main thread.
import AppKit
import SwiftUI

enum Job: UInt32 {
    case refresh, brightness, contrast, level, toggle, input, hdr, hdrSeen, restore, identify
}

struct Monitor: Decodable, Identifiable, Hashable {
    let key: UInt32
    let name: String
    /// If not, the rest means nothing.
    let answers: Bool
    var brightness: Int
    var contrast: Int
    var input: Int
    var level: Int?
    var hdr: Bool?
    var id: UInt32 { key }
}

struct Reading: Decodable {
    var monitors: [Monitor]
    /// The chosen one.
    var key: UInt32

    var one: Monitor? { monitors.first { $0.key == key } }
    var brightness: Int { one?.brightness ?? 0 }
    var contrast: Int { one?.contrast ?? 0 }
    var input: Int { one?.input ?? 0 }
    var level: Int? { one?.level }
    var hdr: Bool? { one?.hdr }

    var answering: [Monitor] { monitors.filter(\.answers) }
    /// What they have in common, or the average.
    func all(_ value: KeyPath<Monitor, Int>) -> Int {
        let v = answering.map { $0[keyPath: value] }
        return v.isEmpty ? 0 : Int((Double(v.reduce(0, +)) / Double(v.count)).rounded())
    }
    /// Nothing if they differ.
    var commonLevel: Int? { Set(answering.map(\.level)).count == 1 ? answering[0].level : nil }
    var commonHdr: Bool? { answering.contains { $0.hdr == nil } ? nil : answering.allSatisfy { $0.hdr == true } }
}

private struct Failure: Decodable {
    let error: String
}

var spanish = xc_spanish()
func tr(_ en: String, _ es: String) -> String { spanish ? es : en }

let inputs: [(code: Int, name: String)] = [(0x0F, "DisplayPort 1"), (0x10, "DisplayPort 2"), (0x11, "HDMI 1"), (0x12, "HDMI 2")]
var levels: [String] { ["Off", tr("Low", "Bajo"), tr("Medium", "Medio"), tr("High", "Alto")] }

private func take(_ text: UnsafeMutablePointer<CChar>?) -> String? {
    guard let text else { return nil }
    defer { xc_free(text) }
    return String(cString: text)
}

private func decode<T: Decodable>(_ type: T.Type, _ text: String) -> T? {
    try? JSONDecoder().decode(type, from: Data(text.utf8))
}

@MainActor
final class Engine: ObservableObject {
    static let shared = Engine()

    @Published var now: Reading? { didSet { MenuBar.shared.update() } }
    @Published var problem: String?
    @Published var busy = false
    @Published var keeps = xc_keeps()
    @Published var keptSdr = Int(xc_kept(false))
    @Published var keptHdr = Int(xc_kept(true))
    /// The panel drives all the monitors, or only the chosen one.
    @Published var panelAll = xc_panel_all()
    @Published var language = Int(xc_language())
    // What the window remembers. (@State needs the whole of Xcode since macOS 27's SDK.)
    @Published var page = Page.image
    @Published var panelOpen = false
    /// Where the icon is over the panel: it grows from there.
    @Published var panelAnchor = UnitPoint.top
    @Published var loginProblem: String?
    @Published var copied = false

    private var chosen: UInt32 = 0
    private var waiting: [(key: UInt32, job: Job, value: UInt32)] = []
    private var again = false
    private var lastHdr: [UInt32: Bool] = [:]
    private let queue = DispatchQueue(label: "monitor", qos: .userInitiated)

    func start() {
        let center = NotificationCenter.default, workspace = NSWorkspace.shared.notificationCenter
        center.addObserver(forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { self.screensChanged() }
        }
        for name in [NSWorkspace.didWakeNotification, NSWorkspace.screensDidWakeNotification, NSWorkspace.sessionDidBecomeActiveNotification] {
            workspace.addObserver(forName: name, object: nil, queue: .main) { _ in
                MainActor.assumeIsolated { self.restore() }
            }
        }
        restore()
    }

    /// All the monitors, also those not seen yet.
    private func restore() { ask(.restore, to: [0]) }

    /// A monitor came or went, or HDR changed here or in System Settings.
    private func screensChanged() {
        let keys = Array(lastHdr.keys)
        queue.async {
            let hdr = keys.map { ($0, xc_hdr($0)) }
            DispatchQueue.main.async {
                for (key, now) in hdr where now >= 0 && self.lastHdr[key] != (now == 1) {
                    self.lastHdr[key] = now == 1
                    self.ask(.hdrSeen, UInt32(now), to: [key])
                }
                // Also after that: the change may have reset the others.
                self.restore()
            }
        }
    }

    func showWindow() { WindowKeeper.shared.show() }

    func choose(_ key: UInt32) {
        chosen = key
        refresh()
    }

    func refresh() { ask(.refresh) }

    /// Queues a change, for the chosen monitor unless told otherwise. Of several of the same kind, only the last one is sent.
    func ask(_ job: Job, _ value: UInt32 = 0, to keys: [UInt32]? = nil) {
        for key in keys ?? [chosen] {
            waiting.removeAll { $0.job == job && $0.key == key }
            waiting.append((key, job, value))
            if job == .hdr { lastHdr[key] = value != 0 }
            guard let i = now?.monitors.firstIndex(where: { $0.key == key }) else { continue }
            switch job {
            case .brightness: now?.monitors[i].brightness = Int(value)
            case .contrast: now?.monitors[i].contrast = Int(value)
            case .level: now?.monitors[i].level = Int(value)
            case .hdr: now?.monitors[i].hdr = value != 0
            default: break
            }
        }
        if !busy { next() }
    }

    private func next() {
        busy = true
        let work = waiting, key = chosen
        waiting = []
        queue.async {
            var failed: String?
            for (to, job, value) in work {
                if let text = take(xc_run(to, job.rawValue, value)) { failed = decode(Failure.self, text)?.error }
            }
            // While more changes are waiting, what the monitor says is already old.
            let more = DispatchQueue.main.sync { !self.waiting.isEmpty }
            let text = more ? nil : take(xc_state(key))
            DispatchQueue.main.async { self.finish(failed, text) }
        }
    }

    private func finish(_ failed: String?, _ text: String?) {
        if !waiting.isEmpty { return next() }
        busy = false
        if let text {
            now = decode(Reading.self, text)
            chosen = now?.key ?? chosen
            for m in now?.monitors ?? [] { lastHdr[m.key] = m.hdr }
            problem = failed ?? decode(Failure.self, text)?.error ?? silent
        } else {
            refresh()
        }
        keptSdr = Int(xc_kept(false))
        keptHdr = Int(xc_kept(true))
    }

    /// Which monitor does not answer while others do.
    private var silent: String? {
        guard let now, let i = now.monitors.firstIndex(where: { !$0.answers }) else { return nil }
        return tr("Monitor \(i + 1) does not answer.", "El monitor \(i + 1) no responde.")
    }

    func setPanelAll(_ on: Bool) {
        panelAll = on
        xc_set_panel_all(on)
    }

    func setKeeps(_ on: Bool) {
        keeps = on
        xc_set_keeps(on, now?.hdr ?? false, Int32(now?.level ?? -1))
        restore()
    }

    func keep(hdr: Bool, _ level: Int) {
        xc_keep(hdr, Int32(level))
        if hdr { keptHdr = level } else { keptSdr = level }
        restore()
    }

    func setLanguage(_ value: Int) {
        xc_set_language(UInt32(value))
        spanish = xc_spanish()
        language = value
        NSApp.mainMenu = menu()
    }

    func copyDiagnostics() {
        let key = chosen
        queue.async {
            let text = take(xc_report(key)) ?? ""
            DispatchQueue.main.async {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(text, forType: .string)
                self.copied = true
            }
        }
    }

    /// Changing the input leaves this Mac without that screen: it is worth asking first.
    func changeInput(_ code: Int) {
        guard let current = now?.input, current != code, let to = inputs.first(where: { $0.code == code })?.name else { return }
        let from = inputs.first { $0.code == current }?.name ?? "DisplayPort"
        let alert = NSAlert()
        alert.messageText = tr("Switch to \(to)?", "¿Cambiar a \(to)?")
        alert.informativeText = tr(
            "The monitor will stop showing this Mac. If nothing is connected there, go back with the joystick: Input → \(from).",
            "El monitor dejará de mostrar este Mac. Si no hay nada conectado ahí, vuelve con el joystick: Entrada → \(from).")
        alert.addButton(withTitle: tr("Switch", "Cambiar"))
        alert.addButton(withTitle: tr("Cancel", "Cancelar"))
        MenuBar.shared.hide()
        NSApp.activate(ignoringOtherApps: true)
        if alert.runModal() == .alertFirstButtonReturn { ask(.input, UInt32(code)) }
        objectWillChange.send()
    }
}
