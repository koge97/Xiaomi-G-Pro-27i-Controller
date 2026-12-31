// Only in DEMO builds: the app takes pictures of its own windows into XC_SHOTS and quits.
import AppKit
import SwiftUI

private typealias Capture = @convention(c) (CGRect, CFArray, UInt32) -> Unmanaged<CGImage>?

/// Glass needs something behind it: a backdrop of our own, never the user's desktop.
@MainActor private let backdrop: NSWindow = {
    let w = NSWindow(contentRect: .zero, styleMask: .borderless, backing: .buffered, defer: false)
    w.contentView = NSHostingView(rootView: MeshGradient(width: 3, height: 3, points: [[0, 0], [0.5, 0], [1, 0], [0, 0.5], [0.6, 0.4], [1, 0.5], [0, 1], [0.5, 1], [1, 1]],
                                                         colors: [.indigo, .blue, .cyan, .purple, .pink, .orange, .blue, .teal, .indigo]))
    return w
}()

@MainActor
private func shoot(_ window: NSWindow, _ name: String, wait: Double = 1) async {
    if wait > 0 {
    backdrop.setFrame(window.frame.insetBy(dx: -40, dy: -40), display: true)
    backdrop.level = window.level
    backdrop.order(.below, relativeTo: window.windowNumber)
    try? await Task.sleep(for: .seconds(wait))
    }
    guard let dir = ProcessInfo.processInfo.environment["XC_SHOTS"], let f = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImageFromArray") else { return }
    // Front to back, by window number.
    var ids = [window, backdrop].map { UnsafeRawPointer(bitPattern: UInt($0.windowNumber)) }
    let list = CFArrayCreate(nil, &ids, ids.count, nil)!
    guard let image = unsafeBitCast(f, to: Capture.self)(.null, list, 0)?.takeRetainedValue() else { return print("no image", name) }
    try? NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: "\(dir)/\(name).png"))
    print(name, image.width, image.height)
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
            e.ask(.identify); await idle(); say("identified")
            e.setKeeps(false); await idle(); e.ask(.level, 0); await idle(); say("end")
            NSApp.terminate(nil)
        }
        return
    }
    if env["XC_MULTI"] != nil { return several(started: Date()) }
    if env["XC_DESK"] != nil { return desk() }
    guard env["XC_SHOTS"] != nil else { return }
    Task { @MainActor in
        await idle()
        for dark in [false, true] {
            NSApp.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            let end = dark ? "-dark" : ""
            e.showWindow()
            await idle()
            for page in Page.allCases {
                e.page = page
                try? await Task.sleep(for: .seconds(0.4))
                await shoot(WindowKeeper.shared.window, "\(page)" + end)
            }
            for page in Page.allCases.reversed() where !dark {
                e.page = page
                try? await Task.sleep(for: .seconds(0.4))
                await shoot(WindowKeeper.shared.window, "\(page)2", wait: 0.3)
            }
            let w = WindowKeeper.shared.window, before = w.frame
            w.performZoom(nil)
            try? await Task.sleep(for: .seconds(0.5))
            print("zoom button", w.standardWindowButton(.zoomButton)?.isEnabled ?? false, "resizable", w.styleMask.contains(.resizable), "same size", w.frame == before)
            WindowKeeper.shared.window.close()
            MenuBar.shared.toggle()
            await idle()
            print("panel", MenuBar.shared.panel.isVisible, MenuBar.shared.panel.frame)
            await shoot(MenuBar.shared.panel, "panel" + end)
            MenuBar.shared.toggle()
            try? await Task.sleep(for: .seconds(0.5))
            print("panel closed", !MenuBar.shared.panel.isVisible)
            let start = Date()
            MenuBar.shared.toggle()
            for i in 0..<6 where !dark {
                try? await Task.sleep(for: .seconds(0.03))
                print("frame", i, Date().timeIntervalSince(start), MenuBar.shared.panel.alphaValue)
                await shoot(MenuBar.shared.panel, "frame\(i)", wait: 0)
            }
            // Closed and opened again before it finishes: it must stay.
            MenuBar.shared.toggle(); try? await Task.sleep(for: .seconds(0.06)); MenuBar.shared.toggle()
            try? await Task.sleep(for: .seconds(0.6))
            print("reopened", MenuBar.shared.panel.isVisible, MenuBar.shared.panel.alphaValue)
            MenuBar.shared.hide()
            try? await Task.sleep(for: .seconds(0.4))
            print("closed again", !MenuBar.shared.panel.isVisible)
            // One click on the icon while open: seen as a click elsewhere and as a click on the icon.
            MenuBar.shared.toggle(); try? await Task.sleep(for: .seconds(0.5))
            MenuBar.shared.clickedElsewhere(); try? await Task.sleep(for: .seconds(0.05)); MenuBar.shared.toggle()
            try? await Task.sleep(for: .seconds(0.5))
            print("icon click closes", !MenuBar.shared.panel.isVisible)
            MenuBar.shared.toggle(); try? await Task.sleep(for: .seconds(0.5))
            print("next one opens", MenuBar.shared.panel.isVisible)
            MenuBar.shared.hide(); try? await Task.sleep(for: .seconds(0.4))
            await idle()
        }
        NSApp.terminate(nil)
    }
}

/// The window and the panel, still for a few seconds, for a picture of the whole desktop taken from outside.
@MainActor
private func desk() {
    let e = Engine.shared
    Task { @MainActor in
        await idle(); e.ask(.level, 3); await idle()
        NSApp.appearance = NSAppearance(named: .darkAqua)
        e.showWindow(); e.page = .dimming; await idle()
        let w = WindowKeeper.shared.window, p = MenuBar.shared.panel
        MenuBar.shared.toggle(); try? await Task.sleep(for: .seconds(0.7))
        // On the monitor itself, under the icon that its menu bar shows too.
        if let v = NSScreen.screens.first(where: { $0.localizedName == "Mi Monitor" })?.frame, let here = p.screen?.frame, here != v {
            let x = (Double(ProcessInfo.processInfo.environment["XC_DESK"]!) ?? 0) + v.minX
            p.setFrameOrigin(NSPoint(x: x - p.frame.width / 2, y: v.maxY - 30 - p.frame.height))
        }
        w.setFrameOrigin(NSPoint(x: p.frame.minX - 70 - w.frame.width, y: p.frame.maxY - 90 - w.frame.height))
        w.orderFrontRegardless(); try? await Task.sleep(for: .seconds(0.8))
        print("ready", p.isVisible, p.frame, w.frame, p.screen?.frame ?? .zero, p.screen?.localizedName ?? "-")
        try? await Task.sleep(for: .seconds(4))
        NSApp.terminate(nil)
    }
}

/// With CONTROL_XIAOMI_DEMO=2 and a HOME of its own: everything about having more than one.
@MainActor
private func several(started: Date) {
    let e = Engine.shared
    func say(_ what: String) {
        let each = (e.now?.monitors ?? []).map { "[b\($0.brightness) c\($0.contrast) L\($0.level ?? -1) \($0.hdr == true ? "HDR" : "SDR")]" }.joined(separator: " ")
        print(what, each, "problem", e.problem ?? "-")
    }
    Task { @MainActor in
        await idle(); say("start after \(String(format: "%.1f", Date().timeIntervalSince(started))) s, keeps \(e.keeps) SDR \(e.keptSdr) HDR \(e.keptHdr), panel for all \(e.panelAll):")
        if ProcessInfo.processInfo.environment["XC_MULTI"] == "again" { return NSApp.terminate(nil) }
        let second = e.now?.monitors.last?.key ?? 0
        e.askAll(.level, 3); await idle(); say("all high")
        e.ask(.level, 1, to: [second]); await idle(); say("second low, common \(e.now?.commonLevel ?? -1):")
        for v in 20...45 { e.askAll(.brightness, UInt32(v)); try? await Task.sleep(for: .seconds(0.01)) }
        await idle(); say("dragged all to 45")
        e.ask(.brightness, 85, to: [second]); await idle(); say("second to 85, average \(e.now?.all(\.brightness) ?? -1):")
        e.ask(.identify); await idle(); say("identified")
        e.setKeeps(true); e.keep(hdr: false, 2); e.keep(hdr: true, 3); await idle(); say("keeping 2 in SDR, 3 in HDR")
        e.askAll(.hdr, 1); await idle(); say("all in HDR")
        e.ask(.hdr, 0, to: [second]); await idle(); say("second back in SDR, common \(String(describing: e.now?.commonHdr)):")
        e.askAll(.hdr, 0); await idle(); say("all in SDR")
        for dark in [false, true] {
            NSApp.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            for all in [true, false] {
                e.setPanelAll(all)
                MenuBar.shared.toggle(); await idle()
                await shoot(MenuBar.shared.panel, "multi-panel-\(all ? "all" : "one")\(dark ? "-dark" : "")")
                MenuBar.shared.toggle(); try? await Task.sleep(for: .seconds(0.5))
            }
        }
        NSApp.appearance = NSAppearance(named: .aqua)
        e.showWindow(); await idle()
        for page in [Page.image, .dimming, .general] {
            e.page = page
            try? await Task.sleep(for: .seconds(0.4))
            await shoot(WindowKeeper.shared.window, "multi-\(page)")
        }
        NSApp.terminate(nil)
    }
}
