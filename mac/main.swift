// Xiaomi G Pro 27i Controller for macOS. With arguments, it is the same command line as elsewhere.
import AppKit
import SwiftUI

/// The monitor, with some zones lit while local dimming is on. It takes the menu bar's colour.
func menuIcon(on: Bool) -> NSImage {
    let image = NSImage(size: NSSize(width: 20, height: 16), flipped: false) { _ in
        NSColor.black.set()
        let screen = NSBezierPath(roundedRect: NSRect(x: 1.75, y: 4.25, width: 16.5, height: 10.5), xRadius: 2.2, yRadius: 2.2)
        screen.lineWidth = 1.5
        screen.stroke()
        NSBezierPath(roundedRect: NSRect(x: 6, y: 0.75, width: 8, height: 1.5), xRadius: 0.75, yRadius: 0.75).fill()
        if on { NSBezierPath(roundedRect: NSRect(x: 10, y: 6.25, width: 6.25, height: 6.5), xRadius: 0.8, yRadius: 0.8).fill() }
        return true
    }
    image.isTemplate = true
    return image
}

struct MenuIcon: View {
    @EnvironmentObject var engine: Engine
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        Image(nsImage: menuIcon(on: (engine.now?.level ?? 0) > 0)).accessibilityLabel("Xiaomi G Pro 27i")
            .onAppear { engine.openWindow = { openSettings() } }
    }
}

final class Delegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_: Notification) {
        Engine.shared.start()
        // The first time, show where everything is.
        if !UserDefaults.standard.bool(forKey: "Welcomed") {
            UserDefaults.standard.set(true, forKey: "Welcomed")
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { Engine.shared.showWindow() }
        }
        #if DEMO
        takeShots()
        #endif
    }
    /// Opened again from Finder or Spotlight: the icon alone would look as if nothing happened.
    func applicationShouldHandleReopen(_: NSApplication, hasVisibleWindows _: Bool) -> Bool {
        Engine.shared.showWindow()
        return false
    }
    func applicationShouldTerminateAfterLastWindowClosed(_: NSApplication) -> Bool { false }
}

struct Controller: App {
    @NSApplicationDelegateAdaptor(Delegate.self) private var delegate
    @ObservedObject private var engine = Engine.shared

    var body: some Scene {
        MenuBarExtra {
            Panel().environmentObject(engine)
        } label: {
            MenuIcon().environmentObject(engine)
        }
        .menuBarExtraStyle(.window)
        Settings { MainWindow().environmentObject(engine) }
    }
}

// Finder and "open" add nothing that starts without a dash.
if CommandLine.arguments.dropFirst().contains(where: { !$0.hasPrefix("-") || $0 == "--help" || $0 == "--ayuda" }) {
    exit(xc_cli())
}
Controller.main()
