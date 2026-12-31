// Xiaomi G Pro 27i Controller for macOS. With arguments, it is the same command line as elsewhere.
import AppKit

final class Delegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_: Notification) {
        NSApp.mainMenu = menu()
        MenuBar.shared.start()
        Engine.shared.start()
        // The first time, show where everything is.
        if !UserDefaults.standard.bool(forKey: "Welcomed") {
            UserDefaults.standard.set(true, forKey: "Welcomed")
            WindowKeeper.shared.show()
        }
        #if DEMO
        takeShots()
        #endif
    }

    /// Opened again from Finder or Spotlight: the icon alone would look as if nothing happened.
    func applicationShouldHandleReopen(_: NSApplication, hasVisibleWindows _: Bool) -> Bool {
        WindowKeeper.shared.show()
        return false
    }
}

/// Only seen while the window is open, but it also gives the usual shortcuts.
@MainActor
func menu() -> NSMenu {
    let name = "Xiaomi G Pro 27i Controller", bar = NSMenu()
    func add(_ title: String, _ items: [(String, Selector, String)]) {
        let entry = NSMenuItem(), menu = NSMenu(title: title)
        items.forEach { menu.addItem(withTitle: $0.0, action: $0.1, keyEquivalent: $0.2) }
        entry.submenu = menu
        bar.addItem(entry)
    }
    add(name, [(tr("Hide", "Ocultar"), #selector(NSApplication.hide(_:)), "h"), (tr("Quit \(name)", "Salir de \(name)"), #selector(NSApplication.terminate(_:)), "q")])
    add(tr("Window", "Ventana"), [(tr("Minimize", "Minimizar"), #selector(NSWindow.performMiniaturize(_:)), "m"), (tr("Close", "Cerrar"), #selector(NSWindow.performClose(_:)), "w")])
    return bar
}

// Finder and "open" add nothing that starts without a dash.
if CommandLine.arguments.dropFirst().contains(where: { !$0.hasPrefix("-") || $0 == "--help" || $0 == "--ayuda" }) {
    exit(xc_cli())
}
let app = NSApplication.shared
let delegate = Delegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
