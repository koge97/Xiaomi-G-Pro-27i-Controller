// Only in DEMO builds: the app takes pictures of its own windows into XC_SHOTS and quits.
import AppKit
import SwiftUI

private typealias Capture = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?

@MainActor
private func shoot(_ window: NSWindow, _ name: String) {
    guard let id = UInt32(exactly: window.windowNumber), let dir = ProcessInfo.processInfo.environment["XC_SHOTS"], let f = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage") else { return }
    // Only this window, at full resolution, shadow included.
    guard let image = unsafeBitCast(f, to: Capture.self)(.null, 8, id, 8)?.takeRetainedValue() else { return print("no image", name) }
    try? NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: "\(dir)/\(name).png"))
    print(name, image.width, image.height)
}

@MainActor
private func button(_ view: NSView?) -> NSButton? {
    guard let view else { return nil }
    if let found = view as? NSButton { return found }
    for v in view.subviews {
        if let found = button(v) { return found }
    }
    return nil
}

@MainActor
private func idle() async {
    try? await Task.sleep(for: .seconds(0.3))
    while Engine.shared.busy { try? await Task.sleep(for: .seconds(0.1)) }
}

@MainActor
func takeShots() {
    setlinebuf(stdout)
    let env = ProcessInfo.processInfo.environment, e = Engine.shared
    func say(_ what: String) { print(what, "level", e.now?.level ?? -1, "hdr", e.now?.hdr ?? false, "brightness", e.now?.brightness ?? -1, "problem", e.problem ?? "-") }
    if env["XC_TEST"] != nil {
        Task { @MainActor in
            await idle(); say("start")
            e.ask(.level, 3); await idle(); say("high")
            for v in stride(from: 100, through: 60, by: -2) { e.ask(.brightness, UInt32(v)); try? await Task.sleep(for: .seconds(0.03)) }
            await idle(); say("dragged to 60")
            e.ask(.brightness, 100); await idle(); say("back to 100")
            e.setKeeps(true); await idle(); e.keep(hdr: true, 2); await idle(); say("keeping high in SDR, medium in HDR")
            e.ask(.hdr, 1); await idle(); try? await Task.sleep(for: .seconds(6)); await idle(); say("HDR on")
            e.ask(.hdr, 0); await idle(); try? await Task.sleep(for: .seconds(6)); await idle(); say("HDR off")
            e.setKeeps(false); await idle(); e.ask(.level, 0); await idle(); say("end")
            NSApp.terminate(nil)
        }
        return
    }
    guard env["XC_SHOTS"] != nil else { return }
    Task { @MainActor in
        await idle()
        for dark in [false, true] {
            NSApp.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            let end = dark ? "-dark" : ""
            e.showWindow()
            for (i, name) in ["monitor", "general", "about"].enumerated() {
                e.tab = i
                try? await Task.sleep(for: .seconds(1))
                if let w = NSApp.windows.first(where: { $0.isVisible && $0.styleMask.contains(.titled) }) { shoot(w, name + end) }
            }
            let bar = NSApp.windows.filter { $0.className.contains("StatusBar") && $0.isVisible && $0.frame.minY > 0 }
            let icon = button(bar.first?.contentView)
            print("icon:", icon?.className ?? "none", icon?.action?.description ?? "no action")
            if let icon, let action = icon.action { NSApp.sendAction(action, to: icon.target, from: icon) } else { icon?.performClick(nil) }
            try? await Task.sleep(for: .seconds(1.5))
            for w in NSApp.windows where w.isVisible { print("  ", w.className, w.frame) }
            if let w = NSApp.windows.first(where: { $0.isVisible && $0.frame.width == 300 }) { shoot(w, "panel" + end) }
            if let w = bar.first(where: { $0.isVisible }) { shoot(w, "icon" + end) }
            button(bar.first?.contentView)?.performClick(nil)
            await idle()
        }
        NSApp.terminate(nil)
    }
}
